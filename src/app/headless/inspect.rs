//! Tree JSON serialization, per-frame JSONL tracing, and target lookup for
//! headless CLI runs (`--tree`, `--trace`, `click_key`, `click_label`).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use lumina::{InteractionContext, Role, View, ViewTree};

use super::SnapError;

/// Serializes the laid-out main `ViewTree` and any active overlay trees as
/// formatted JSON, including bounds, keys, text, accessibility attributes, and
/// focus/hover state.
pub(crate) fn serialize_tree_json(tree: &ViewTree, state: &InteractionContext) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str("{\n  \"root\": ");
    write_view_node(&mut out, tree, tree.root(), state, 2);
    out.push_str(",\n  \"overlays\": [");
    let mut first = true;
    for overlay in tree.overlays() {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str("\n    {\n      \"key\": ");
        write_json_str(&mut out, &overlay.key);
        out.push_str(",\n      \"root\": ");
        write_view_node(&mut out, &overlay.tree, overlay.tree.root(), state, 6);
        out.push_str("\n    }");
    }
    if !first {
        out.push_str("\n  ");
    }
    out.push_str("]\n}\n");
    out
}

fn write_view_node(
    out: &mut String,
    tree: &ViewTree,
    view: &View,
    state: &InteractionContext,
    indent: usize,
) {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 2);
    let id = view.id();
    let bounds = tree
        .get_bounds(id)
        .map(|r| [r.x, r.y, r.width, r.height])
        .unwrap_or([0.0; 4]);
    let a11y = view.a11y();

    out.push_str("{\n");
    let _ = writeln!(out, "{inner}\"id\": {},", id.0);

    if let Some(key) = view.get_key() {
        let _ = write!(out, "{inner}\"key\": ");
        write_json_str(out, key);
        out.push_str(",\n");
        if state.is_focused(key) {
            let _ = writeln!(out, "{inner}\"focused\": true,");
        }
        if state.is_hovered(key) {
            let _ = writeln!(out, "{inner}\"hovered\": true,");
        }
    }

    if a11y.role != Role::GenericContainer {
        let _ = write!(out, "{inner}\"role\": ");
        write_json_str(out, &format!("{:?}", a11y.role));
        out.push_str(",\n");
    }
    if let Some(label) = &a11y.label {
        let _ = write!(out, "{inner}\"label\": ");
        write_json_str(out, label);
        out.push_str(",\n");
    }
    if let Some(tc) = view.text_content() {
        let _ = write!(out, "{inner}\"text\": ");
        write_json_str(out, &tc.text);
        out.push_str(",\n");
    }
    if let Some(val) = a11y.published_value() {
        let _ = write!(out, "{inner}\"value\": ");
        write_json_str(out, &val);
        out.push_str(",\n");
    }
    if a11y.disabled {
        let _ = writeln!(out, "{inner}\"disabled\": true,");
    }
    if let Some(expanded) = a11y.expanded {
        let _ = writeln!(out, "{inner}\"expanded\": {expanded},");
    }
    if let Some(selected) = a11y.selected {
        let _ = writeln!(out, "{inner}\"selected\": {selected},");
    }
    if let Some(checked) = a11y.checked {
        let _ = writeln!(out, "{inner}\"checked\": {checked},");
    }

    let _ = writeln!(
        out,
        "{inner}\"bounds\": [{}, {}, {}, {}],",
        fmt_f32(bounds[0]),
        fmt_f32(bounds[1]),
        fmt_f32(bounds[2]),
        fmt_f32(bounds[3])
    );

    let children = view.child_views();
    if children.is_empty() {
        let _ = writeln!(out, "{inner}\"children\": []");
    } else {
        let _ = write!(out, "{inner}\"children\": [");
        for (i, child) in children.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('\n');
            out.push_str(&" ".repeat(indent + 4));
            write_view_node(out, tree, child, state, indent + 4);
        }
        let _ = writeln!(out, "\n{inner}]");
    }
    let _ = write!(out, "{pad}}}");
}

/// Counts total views across the root tree and all active overlays.
pub(crate) fn count_views(tree: &ViewTree) -> usize {
    let mut total = count_subtree(tree.root());
    for overlay in tree.overlays() {
        total += count_subtree(overlay.tree.root());
    }
    total
}

fn count_subtree(view: &View) -> usize {
    1 + view.child_views().iter().map(count_subtree).sum::<usize>()
}

/// Finds the center `(x, y)` of the laid-out view with `.key(target)`, searching
/// topmost active overlays before the main tree.
pub(crate) fn find_center_by_key(tree: &ViewTree, target: &str) -> Option<(f32, f32)> {
    let overlays: Vec<_> = tree.overlays().collect();
    for overlay in overlays.into_iter().rev() {
        if let Some(id) = overlay.tree.find_view_by_key(target)
            && let Some(r) = overlay.tree.get_bounds(id)
        {
            return Some((r.x + r.width * 0.5, r.y + r.height * 0.5));
        }
    }
    let id = tree.find_view_by_key(target)?;
    let r = tree.get_bounds(id)?;
    Some((r.x + r.width * 0.5, r.y + r.height * 0.5))
}

/// Finds the center `(x, y)` of the first laid-out view whose accessibility
/// label or text content equals `target`, searching topmost active overlays
/// before the main tree.
pub(crate) fn find_center_by_label(tree: &ViewTree, target: &str) -> Option<(f32, f32)> {
    let overlays: Vec<_> = tree.overlays().collect();
    for overlay in overlays.into_iter().rev() {
        if let Some(center) = find_label_in_tree(&overlay.tree, overlay.tree.root(), target) {
            return Some(center);
        }
    }
    find_label_in_tree(tree, tree.root(), target)
}

fn find_label_in_tree(tree: &ViewTree, view: &View, target: &str) -> Option<(f32, f32)> {
    let label_matches = view.a11y().label.as_deref() == Some(target);
    let text_matches = view
        .text_content()
        .is_some_and(|tc| tc.text.as_str() == target);
    if (label_matches || text_matches)
        && let Some(r) = tree.get_bounds(view.id())
        && r.width > 0.0
        && r.height > 0.0
    {
        return Some((r.x + r.width * 0.5, r.y + r.height * 0.5));
    }
    for child in view.child_views() {
        if let Some(found) = find_label_in_tree(tree, child, target) {
            return Some(found);
        }
    }
    None
}

// =============================================================================
// Per-frame JSONL trace + lightweight motion-discontinuity tracking
// =============================================================================

#[derive(Debug, Clone, Copy)]
struct RegionSample {
    cx: f32,
    cy: f32,
    opacity: f32,
    prev_speed: Option<f32>,
}

/// Accumulates JSONL trace lines across virtual frames in a headless run.
pub(crate) struct TraceLog {
    lines: Vec<String>,
    prev_regions: HashMap<String, RegionSample>,
}

/// Per-frame metrics recorded into a [`TraceLog`].
pub(crate) struct TraceFrameInput<'a> {
    pub frame: usize,
    pub time_ms: f64,
    pub event: &'a str,
    pub rebuilt: bool,
    pub partial_patches: usize,
    pub animations_active: bool,
    pub has_continuous: bool,
}

impl TraceLog {
    pub(crate) fn new() -> Self {
        Self {
            lines: Vec::new(),
            prev_regions: HashMap::new(),
        }
    }

    /// Records one frame, checking keyed laid-out views (including active
    /// overlays and node transforms) for sudden position jumps or opacity pops
    /// relative to the previous frame.
    pub(crate) fn record(&mut self, input: TraceFrameInput<'_>, tree: &ViewTree) {
        let mut keyed = Vec::new();
        collect_keyed_regions(tree, tree.root(), &mut keyed);
        for overlay in tree.overlays() {
            collect_keyed_regions(&overlay.tree, overlay.tree.root(), &mut keyed);
        }

        let mut jumps = Vec::new();
        let mut next_regions = HashMap::with_capacity(keyed.len());

        for (key, cx, cy, opacity) in &keyed {
            let mut speed_now = None;

            if let Some(prev) = self.prev_regions.get(key) {
                let dist = ((cx - prev.cx).powi(2) + (cy - prev.cy).powi(2)).sqrt();
                speed_now = Some(dist);
                // Flag large abrupt jumps relative to prior motion (>24px jump
                // after resting, or >4x speed spike above 16px).
                if let Some(prev_speed) = prev.prev_speed {
                    let spiked = if prev_speed < 0.5 {
                        dist > 24.0
                    } else {
                        dist > 16.0 && dist > prev_speed * 4.0
                    };
                    if spiked {
                        jumps.push(format!("jump:{key}:{dist:.1}px"));
                    }
                }
                let opacity_delta = (opacity - prev.opacity).abs();
                if opacity_delta > 0.5 {
                    jumps.push(format!("pop:{key}:{opacity_delta:.2}"));
                }
            }

            next_regions.insert(
                key.clone(),
                RegionSample {
                    cx: *cx,
                    cy: *cy,
                    opacity: *opacity,
                    prev_speed: speed_now,
                },
            );
        }
        self.prev_regions = next_regions;

        let mut line = String::with_capacity(192);
        let _ = write!(
            line,
            "{{\"frame\":{},\"time_ms\":{:.3},\"event\":",
            input.frame, input.time_ms
        );
        write_json_str(&mut line, input.event);
        let _ = write!(
            line,
            ",\"rebuilt\":{},\"partial_patches\":{},\"animations_active\":{},\"has_continuous\":{},\"node_count\":{},\"overlay_count\":{},\"tracked_regions\":{}",
            input.rebuilt,
            input.partial_patches,
            input.animations_active,
            input.has_continuous,
            count_views(tree),
            tree.overlay_count(),
            keyed.len(),
        );
        if !jumps.is_empty() {
            line.push_str(",\"discontinuities\":[");
            for (i, j) in jumps.iter().enumerate() {
                if i > 0 {
                    line.push(',');
                }
                write_json_str(&mut line, j);
            }
            line.push(']');
        }
        line.push('}');
        self.lines.push(line);
    }

    pub(crate) fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            out.push_str(line);
            out.push('\n');
        }
        out
    }
}

fn collect_keyed_regions(tree: &ViewTree, view: &View, out: &mut Vec<(String, f32, f32, f32)>) {
    // Skip engine-synthesized positional path keys (`__…`), which recycle
    // across unrelated views on screen swaps rather than naming a stable item.
    if let Some(key) = view.get_key()
        && !key.starts_with("__")
        && let Some(bounds) = tree.get_bounds(view.id())
    {
        let (tx, ty, opacity) = tree
            .get_node_transform(view.id())
            .map(|nt| (nt.offset.0, nt.offset.1, nt.opacity))
            .unwrap_or((0.0, 0.0, 1.0));
        let cx = bounds.x + bounds.width * 0.5 + tx;
        let cy = bounds.y + bounds.height * 0.5 + ty;
        out.push((key.to_owned(), cx, cy, opacity));
    }
    for child in view.child_views() {
        collect_keyed_regions(tree, child, out);
    }
}

/// Atomically writes UTF-8 text to `path` via a sibling `.partial` file.
pub(crate) fn write_text_atomic(path: &Path, content: &str) -> Result<(), SnapError> {
    let Some(file_name) = path.file_name() else {
        return Err(SnapError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("output path has no file name: {}", path.display()),
        )));
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut partial_name = file_name.to_os_string();
    partial_name.push(".partial");
    let partial = path.with_file_name(partial_name);
    std::fs::write(&partial, content)?;
    if let Err(err) = std::fs::rename(&partial, path) {
        let _ = std::fs::remove_file(&partial);
        return Err(SnapError::Io(err));
    }
    Ok(())
}

fn fmt_f32(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    // Trim trailing `.0` noise for cleaner JSON output.
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}")
    }
}

pub(crate) fn write_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{Style, View};

    #[test]
    fn serializes_tree_and_finds_targets_by_key_and_label() {
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .children(vec![
                View::new()
                    .key("save-btn")
                    .role(Role::Button)
                    .label("Save")
                    .text("Save")
                    .style(Style::new().width(100.0).height(40.0)),
            ]);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let state = InteractionContext::new();

        let json = serialize_tree_json(&tree, &state);
        assert!(json.contains("\"key\": \"save-btn\""));
        assert!(json.contains("\"role\": \"Button\""));
        assert!(json.contains("\"label\": \"Save\""));
        assert!(json.contains("\"bounds\": [0, 0, 100, 40]"));

        assert_eq!(find_center_by_key(&tree, "save-btn"), Some((50.0, 20.0)));
        assert_eq!(find_center_by_label(&tree, "Save"), Some((50.0, 20.0)));
        assert_eq!(find_center_by_key(&tree, "missing"), None);
    }

    #[test]
    fn json_string_escaping_handles_quotes_newlines_and_controls() {
        let mut out = String::new();
        write_json_str(&mut out, "a\"b\\c\n\t\x01");
        assert_eq!(out, "\"a\\\"b\\\\c\\n\\t\\u0001\"");
    }
}

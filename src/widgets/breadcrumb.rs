//! Breadcrumb navigation — clickable path trail with separator glyphs.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::breadcrumb;
//!
//! let view = breadcrumb(&["Home", "Documents", "Reports"])
//!     .on_navigate(|index| println!("Navigate to segment {index}"))
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, Radius, Space, Style, View};

use lumina::Role;

use crate::theme::{FocusIndicatorStyle, StyledText, TextMetrics, Theme, ThemeContext};

// =============================================================================
// Theme Data
// =============================================================================

#[derive(Debug, Clone)]
struct BreadcrumbThemeData {
    font: TextMetrics,
    text_color: Color,
    active_color: Color,
    separator_color: Color,
    hover_color: Color,
    separator: String,
    gap: f32,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl BreadcrumbThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.breadcrumb().debug_validate();
        let colors = theme.colors();
        let bt = theme.breadcrumb();
        let focus = theme.focus_ring();

        Self {
            font: theme.text_style(bt.text),
            text_color: colors.primary,
            active_color: colors.text,
            separator_color: colors.text_secondary,
            hover_color: colors.hover_overlay,
            separator: bt.separator.clone(),
            gap: bt.gap,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// Breadcrumb Builder
// =============================================================================

/// Builder for the breadcrumb widget.
pub struct Breadcrumb {
    segments: Vec<String>,
    on_navigate: Option<Box<dyn Fn(usize) + 'static>>,
    max_visible: Option<usize>,
    colors: Option<BreadcrumbThemeData>,
}

impl Breadcrumb {
    fn new(segments: &[impl AsRef<str>]) -> Self {
        Self {
            segments: segments.iter().map(|s| s.as_ref().to_string()).collect(),
            on_navigate: None,
            max_visible: None,
            colors: None,
        }
    }

    /// Sets the navigation callback, called with the segment index when clicked.
    pub fn on_navigate(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_navigate = Some(Box::new(f));
        self
    }

    /// Limits the number of visible segments. Middle segments are replaced with "…".
    pub fn truncate(mut self, max_visible: usize) -> Self {
        self.max_visible = Some(max_visible);
        self
    }

    /// Sets the separator string (default: "/").
    pub fn separator(mut self, sep: impl Into<String>) -> Self {
        // Ensure colors are resolved so we can modify the separator field
        let colors = self.colors.get_or_insert_with(|| {
            BreadcrumbThemeData::from_theme(&*ThemeContext::current_theme())
        });
        colors.separator = sep.into();
        self
    }

    /// Uses a specific theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(BreadcrumbThemeData::from_theme(theme));
        self
    }

    /// Builds the breadcrumb view.
    pub fn build(self) -> View {
        let segments = self.apply_truncation();
        let tc = self
            .colors
            .unwrap_or_else(|| BreadcrumbThemeData::from_theme(&*ThemeContext::current_theme()));
        let on_navigate = self.on_navigate.map(std::rc::Rc::new);
        let last_idx = segments.len().saturating_sub(1);

        let mut children = Vec::new();

        let is_rtl = crate::current_direction().is_rtl();
        let separator_text: std::borrow::Cow<'_, str> = if is_rtl {
            let mirrored: String = tc
                .separator
                .chars()
                .map(|c| match c {
                    '>' => '<',
                    '<' => '>',
                    '\u{203A}' => '\u{2039}', // › -> ‹
                    '\u{2039}' => '\u{203A}', // ‹ -> ›
                    '\u{00BB}' => '\u{00AB}', // » -> «
                    '\u{00AB}' => '\u{00BB}', // « -> »
                    '\u{2192}' => '\u{2190}', // → -> ←
                    '\u{2190}' => '\u{2192}', // ← -> →
                    '\u{25B8}' => '\u{25C2}', // ▸ -> ◂
                    '\u{25C2}' => '\u{25B8}', // ◂ -> ▸
                    '\u{25B6}' => '\u{25C0}', // ▶ -> ◀
                    '\u{25C0}' => '\u{25B6}', // ◀ -> ▶
                    other => other,
                })
                .collect();
            std::borrow::Cow::Owned(mirrored)
        } else {
            std::borrow::Cow::Borrowed(tc.separator.as_str())
        };

        for (i, (label, original_index)) in segments.iter().enumerate() {
            // Separator before non-first segments
            if i > 0 {
                children.push(
                    View::new()
                        .text(separator_text.as_ref())
                        .typography(tc.font)
                        .text_color(tc.separator_color)
                        .style(Style::new().pointer_events(false))
                        // Punctuation between the levels: a reader wants the
                        // trail, not a slash between every word of it.
                        .a11y_hidden(true),
                );
            }

            let is_last = i == last_idx;
            let is_ellipsis = label == "\u{2026}"; // …

            // The ellipsis stands for dropped levels and does nothing, so it
            // reads as the separators do, not as a link.
            let text_color = if is_last {
                tc.active_color
            } else if is_ellipsis {
                tc.separator_color
            } else {
                tc.text_color
            };

            let mut segment_style = Style::new()
                .padding_inline_start(Space::Px(4.0))
                .padding_inline_end(Space::Px(4.0))
                .corner_radius(Radius::Px(3.0));

            if !is_last && !is_ellipsis {
                segment_style = segment_style.cursor(CursorStyle::Pointer);
            }

            let mut segment_view = View::new()
                .style(segment_style)
                .text(label)
                .truncate()
                .typography(tc.font)
                .text_color(text_color);

            if !is_last && !is_ellipsis {
                segment_view = super::focus::focus_on_itself(
                    segment_view
                        .focusable(true)
                        .hover_style(lumina::StyleOverride::new().background(tc.hover_color))
                        .pressed_style(lumina::StyleOverride::new().brightness(-0.08)),
                    tc.focus_style,
                    tc.focus_width,
                    tc.focus_color,
                    tc.focus_offset,
                );

                if let Some(ref nav) = on_navigate {
                    let nav = nav.clone();
                    let idx = *original_index;
                    segment_view = segment_view.on_click(move || {
                        nav(idx);
                    });
                }

                segment_view = segment_view.role(Role::Link).label(label);
            } else if is_last {
                // The current page: not a link, but it is what says where the
                // reader is, so it is named rather than left out.
                segment_view = segment_view.role(Role::Label).label(label);
            } else if is_ellipsis {
                // The character stands for the levels that were dropped, and
                // "…" is not what a reader needs to hear about them.
                let hidden = self.segments.len() + 1 - segments.len();
                segment_view = segment_view.role(Role::Label).label(if hidden == 1 {
                    "1 more level".to_string()
                } else {
                    format!("{hidden} more levels")
                });
            }

            children.push(segment_view);
        }

        let row_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .gap(Space::Px(tc.gap));

        let mut view = View::new().style(row_style).children(children);

        view = view.role(Role::Navigation).label("Breadcrumb");

        view
    }

    /// Returns (label, original_index) pairs, applying truncation if needed.
    fn apply_truncation(&self) -> Vec<(String, usize)> {
        let segments = &self.segments;

        if let Some(max) = self.max_visible
            && segments.len() > max
            && max >= 3
        {
            // Show first, ellipsis, then last (max-2) segments
            let tail_count = max - 2;
            let tail_start = segments.len() - tail_count;

            let mut result = vec![(segments[0].clone(), 0)];
            result.push(("\u{2026}".to_string(), 0)); // …
            for (i, s) in segments.iter().enumerate().skip(tail_start) {
                result.push((s.clone(), i));
            }
            return result;
        }

        segments
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i))
            .collect()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a breadcrumb navigation trail.
///
/// # Example
///
/// ```ignore
/// breadcrumb(&["Home", "Documents", "Reports"])
///     .on_navigate(|index| println!("Clicked segment {index}"))
///     .build()
/// ```
pub fn breadcrumb(segments: &[impl AsRef<str>]) -> Breadcrumb {
    Breadcrumb::new(segments)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumb_creates() {
        let _view = breadcrumb(&["Home", "Docs"]).build();
    }

    #[test]
    fn breadcrumb_with_navigate() {
        let clicked = std::cell::Cell::new(usize::MAX);
        let _view = breadcrumb(&["A", "B", "C"])
            .on_navigate(move |i| clicked.set(i))
            .build();
    }

    #[test]
    fn breadcrumb_truncation() {
        let bc = Breadcrumb::new(&["A", "B", "C", "D", "E"]);
        let bc = bc.truncate(3);
        let segments = bc.apply_truncation();
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].0, "A");
        assert_eq!(segments[1].0, "\u{2026}");
        assert_eq!(segments[2].0, "E");
    }

    #[test]
    fn breadcrumb_no_truncation_when_short() {
        let bc = Breadcrumb::new(&["A", "B"]);
        let bc = bc.truncate(5);
        let segments = bc.apply_truncation();
        assert_eq!(segments.len(), 2);
    }

    #[test]
    fn breadcrumb_custom_separator() {
        let _view = breadcrumb(&["A", "B"]).separator(">").build();
    }
}

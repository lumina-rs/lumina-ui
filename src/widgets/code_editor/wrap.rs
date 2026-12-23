//! Variable line-height tracking for soft-wrapped documents using an $O(\log n)$
//! `f64` Fenwick tree, falling back to $O(1)$ arithmetic when soft-wrap is off.

use lumina::text::{EditDelta, RopeSnapshot};

/// Tracks per-line visual heights and cumulative `f64` Y offsets for a document.
///
/// - When `soft_wrap` is disabled, every line has identical height `line_height`,
///   so all queries run in $O(1)$ time with zero heap memory (scaling to 10M+ lines).
/// - When `soft_wrap` is enabled, a Fenwick tree stores per-line heights seeded
///   from an estimated wrap count and refined from measured `TextHitCache` row
///   counts as lines enter the viewport.
#[derive(Clone, Debug)]
pub(crate) struct LineHeightMap {
    soft_wrap: bool,
    line_count: usize,
    line_height: f32,
    wrap_width: f32,
    est_char_width: f32,
    /// Per-line heights (populated only when `soft_wrap == true`).
    heights: Vec<f32>,
    /// 1-indexed Fenwick tree of `f64` heights (`tree.len() == line_count + 1`).
    tree: Vec<f64>,
    total: f64,
}

impl LineHeightMap {
    pub(crate) fn new(line_count: usize, line_height: f32, soft_wrap: bool) -> Self {
        let lh = line_height.max(1.0);
        let count = line_count.max(1);
        let mut map = Self {
            soft_wrap,
            line_count: count,
            line_height: lh,
            wrap_width: 0.0,
            est_char_width: (lh * 0.48).max(4.0),
            heights: Vec::new(),
            tree: Vec::new(),
            total: count as f64 * f64::from(lh),
        };
        if soft_wrap {
            map.rebuild_uniform(count);
        }
        map
    }

    #[inline]
    pub(crate) fn line_height(&self) -> f32 {
        self.line_height
    }

    #[inline]
    pub(crate) fn total_height(&self) -> f64 {
        if !self.soft_wrap {
            self.line_count as f64 * f64::from(self.line_height)
        } else {
            self.total
        }
    }

    /// Reconfigures line-height / wrap mode / wrap width, rebuilding the
    /// Fenwick estimates only when geometry actually changed.
    pub(crate) fn sync_config(
        &mut self,
        snap: &RopeSnapshot,
        line_height: f32,
        soft_wrap: bool,
        wrap_width: f32,
        est_char_width: f32,
    ) -> bool {
        let lh = line_height.max(1.0);
        let count = snap.line_count().max(1);
        let cw = est_char_width.max(4.0);
        let width_changed = soft_wrap && (self.wrap_width - wrap_width).abs() > 1.0;
        let lh_changed = (self.line_height - lh).abs() > 0.01;
        let mode_changed = self.soft_wrap != soft_wrap;
        let count_changed = self.line_count != count;

        if !mode_changed && !lh_changed && !width_changed && !count_changed {
            return false;
        }

        self.soft_wrap = soft_wrap;
        self.line_height = lh;
        self.wrap_width = wrap_width;
        self.est_char_width = cw;
        self.line_count = count;

        if !soft_wrap {
            self.heights.clear();
            self.tree.clear();
            self.total = count as f64 * f64::from(lh);
            return true;
        }

        self.rebuild_estimated(snap);
        true
    }

    /// Applies edit deltas to keep line counts and heights synchronized.
    pub(crate) fn apply_deltas(&mut self, snap: &RopeSnapshot, deltas: &[EditDelta]) {
        let new_count = snap.line_count().max(1);
        if !self.soft_wrap {
            self.line_count = new_count;
            self.total = new_count as f64 * f64::from(self.line_height);
            return;
        }
        if deltas
            .iter()
            .any(|d| d.old_line_breaks != d.new_line_breaks)
            || new_count != self.heights.len()
        {
            self.line_count = new_count;
            self.rebuild_estimated(snap);
        } else {
            for d in deltas {
                let line = d.start_pos.line;
                if line < self.heights.len() {
                    let est = self.estimate_line_height(snap, line);
                    self.set_height(line, est);
                }
            }
        }
    }

    fn rebuild_uniform(&mut self, count: usize) {
        self.heights = vec![self.line_height; count];
        self.build_fenwick();
    }

    fn rebuild_estimated(&mut self, snap: &RopeSnapshot) {
        let count = snap.line_count().max(1);
        self.heights.clear();
        self.heights.reserve(count);
        for line in 0..count {
            self.heights.push(self.estimate_line_height(snap, line));
        }
        self.build_fenwick();
    }

    fn estimate_line_height(&self, snap: &RopeSnapshot, line: usize) -> f32 {
        if self.wrap_width <= self.est_char_width * 2.0 {
            return self.line_height;
        }
        let cols = (self.wrap_width / self.est_char_width).floor().max(1.0) as usize;
        let bytes = snap.line_content_byte_range(line).map_or(0, |r| r.len());
        let rows = bytes.max(1).div_ceil(cols).max(1);
        rows as f32 * self.line_height
    }

    fn build_fenwick(&mut self) {
        let n = self.heights.len();
        self.tree.clear();
        self.tree.resize(n + 1, 0.0);
        let mut total = 0.0_f64;
        for (i, &h) in self.heights.iter().enumerate() {
            let h64 = f64::from(h);
            total += h64;
            let idx = i + 1;
            self.tree[idx] += h64;
            let parent = idx + (idx & idx.wrapping_neg());
            if parent <= n {
                self.tree[parent] += self.tree[idx];
            }
        }
        self.total = total;
    }

    /// Updates the measured height of `line`, returning `(changed, delta_px)`.
    pub(crate) fn update_measured_rows(&mut self, line: usize, visual_rows: usize) -> (bool, f64) {
        if !self.soft_wrap || line >= self.heights.len() {
            return (false, 0.0);
        }
        let new_h = visual_rows.max(1) as f32 * self.line_height;
        let old_h = self.heights[line];
        if (new_h - old_h).abs() < 0.5 {
            return (false, 0.0);
        }
        let delta = f64::from(new_h) - f64::from(old_h);
        self.set_height(line, new_h);
        (true, delta)
    }

    fn set_height(&mut self, line: usize, new_h: f32) {
        let Some(slot) = self.heights.get_mut(line) else {
            return;
        };
        let delta = f64::from(new_h) - f64::from(*slot);
        *slot = new_h;
        self.total += delta;
        let n = self.heights.len();
        let mut idx = line + 1;
        while idx <= n {
            self.tree[idx] += delta;
            idx += idx & idx.wrapping_neg();
        }
    }

    /// Returns the visual height of `line` in logical pixels.
    #[inline]
    pub(crate) fn height(&self, line: usize) -> f32 {
        if !self.soft_wrap {
            self.line_height
        } else {
            self.heights.get(line).copied().unwrap_or(self.line_height)
        }
    }

    /// Returns the cumulative `f64` Y-top offset of `line`.
    pub(crate) fn line_top(&self, line: usize) -> f64 {
        let clamped = line.min(self.line_count);
        if !self.soft_wrap {
            return clamped as f64 * f64::from(self.line_height);
        }
        if clamped == self.line_count {
            return self.total;
        }
        let mut sum = 0.0_f64;
        let mut idx = clamped;
        while idx > 0 {
            sum += self.tree[idx];
            idx &= idx - 1;
        }
        sum
    }

    /// Finds the 0-based line index covering document offset `y`.
    pub(crate) fn line_at_y(&self, y: f64) -> usize {
        if self.line_count <= 1 || y <= 0.0 {
            return 0;
        }
        let last = self.line_count - 1;
        if !self.soft_wrap {
            let idx = (y / f64::from(self.line_height)).floor();
            return (idx.max(0.0) as usize).min(last);
        }
        if y >= self.total {
            return last;
        }
        // Binary lifting over Fenwick tree in O(log n).
        let n = self.heights.len();
        let mut idx = 0usize;
        let mut acc = 0.0_f64;
        let mut bit = n.next_power_of_two();
        while bit > 0 {
            let next = idx + bit;
            if next <= n && acc + self.tree[next] <= y {
                acc += self.tree[next];
                idx = next;
            }
            bit >>= 1;
        }
        idx.min(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::text::TextRope;

    #[test]
    fn uniform_mode_scales_to_ten_million_lines_with_exact_f64() {
        let map = LineHeightMap::new(10_000_000, 20.0, false);
        assert_eq!(map.total_height(), 200_000_000.0);
        assert_eq!(map.line_top(9_999_999), 199_999_980.0);
        assert_eq!(map.line_at_y(199_999_985.5), 9_999_999);
    }

    #[test]
    fn fenwick_soft_wrap_tracks_measured_updates() {
        let rope = TextRope::from_str("short\nshort\nshort\nshort");
        let snap = rope.snapshot();
        let mut map = LineHeightMap::new(snap.line_count(), 20.0, true);
        map.sync_config(&snap, 20.0, true, 400.0, 8.0);
        assert_eq!(map.total_height(), 80.0);

        let (changed, delta) = map.update_measured_rows(1, 3);
        assert!(changed);
        assert_eq!(delta, 40.0);
        assert_eq!(map.total_height(), 120.0);
        assert_eq!(map.line_top(2), 80.0);
        assert_eq!(map.line_at_y(79.0), 1);
        assert_eq!(map.line_at_y(80.0), 2);
    }
}

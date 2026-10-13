//! A field's text as a password field draws it: one mask character per
//! grapheme, except a just-typed grapheme it echoes in clear, with byte
//! offsets mapped between the text and what is drawn.
//!
//! The mask is what the text view holds, so the text itself never reaches
//! layout, the glyph caches, or the hit-test cache. Offsets cross over in
//! both directions: the caret and selection are drawn at masked offsets, and
//! a click resolves to a masked offset that has to become a text offset.

use std::ops::Range;

use lumina::TextEditInfo;
use unicode_segmentation::UnicodeSegmentation;

/// A text drawn masked, and the map between its offsets and the drawn ones.
pub(crate) struct MaskedText {
    shown: String,
    /// The text's byte offset at every grapheme boundary, from 0 to its length.
    boundaries: Vec<usize>,
    /// The drawn offset at each of those boundaries.
    shown_boundaries: Vec<usize>,
}

impl MaskedText {
    /// Masks every grapheme of `text` but the one spanning `echo`, if any.
    pub(crate) fn new(text: &str, mask: char, echo: Option<Range<usize>>) -> Self {
        let mut shown = String::new();
        let mut boundaries = vec![0];
        let mut shown_boundaries = vec![0];
        for (start, grapheme) in text.grapheme_indices(true) {
            let end = start + grapheme.len();
            if echo.as_ref() == Some(&(start..end)) {
                shown.push_str(grapheme);
            } else {
                shown.push(mask);
            }
            boundaries.push(end);
            shown_boundaries.push(shown.len());
        }
        Self {
            shown,
            boundaries,
            shown_boundaries,
        }
    }

    /// What the field draws.
    pub(crate) fn shown(&self) -> &str {
        &self.shown
    }

    /// The drawn offset of a text offset. One inside a grapheme takes the
    /// grapheme's start, as the caret never stands inside one.
    pub(crate) fn to_shown(&self, offset: usize) -> usize {
        let grapheme = self
            .boundaries
            .partition_point(|&boundary| boundary <= offset)
            .saturating_sub(1);
        self.shown_boundaries.get(grapheme).copied().unwrap_or(0)
    }

    /// The text offset of a drawn offset. One inside a drawn grapheme takes
    /// its start, and one past the drawing is the end.
    pub(crate) fn to_text(&self, shown: usize) -> usize {
        let grapheme = self
            .shown_boundaries
            .partition_point(|&boundary| boundary <= shown)
            .saturating_sub(1);
        self.boundaries.get(grapheme).copied().unwrap_or(0)
    }

    /// `info` with its caret and selection moved from text offsets to drawn
    /// ones.
    pub(crate) fn shown_edit_info(&self, mut info: TextEditInfo) -> TextEditInfo {
        if let Some(caret) = info.caret.as_mut() {
            caret.byte_offset = self.to_shown(caret.byte_offset);
        }
        if let Some(selection) = info.selection.as_mut() {
            selection.anchor = self.to_shown(selection.anchor);
            selection.active = self.to_shown(selection.active);
        }
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_mask_per_grapheme() {
        // "é" as e + combining acute is one grapheme of three bytes, and a
        // family emoji is one grapheme of several code points.
        let text = "ae\u{301}👨‍👩‍👧z";
        let masked = MaskedText::new(text, '•', None);
        assert_eq!(masked.shown(), "••••");
    }

    #[test]
    fn offsets_cross_over_at_grapheme_boundaries() {
        let text = "ae\u{301}x";
        let masked = MaskedText::new(text, '•', None);
        let bullet = '•'.len_utf8();
        // Boundaries in the text: 0, 1 (after a), 4 (after é), 5 (after x).
        for (text_offset, shown) in [(0, 0), (1, bullet), (4, 2 * bullet), (5, 3 * bullet)] {
            assert_eq!(masked.to_shown(text_offset), shown);
            assert_eq!(masked.to_text(shown), text_offset);
        }
    }

    #[test]
    fn an_offset_inside_a_grapheme_takes_its_start() {
        let masked = MaskedText::new("ae\u{301}x", '•', None);
        assert_eq!(masked.to_shown(2), '•'.len_utf8());
        assert_eq!(masked.to_shown(3), '•'.len_utf8());
    }

    #[test]
    fn a_drawn_offset_past_the_mask_is_the_end() {
        let masked = MaskedText::new("abc", '●', None);
        assert_eq!(masked.to_text(1000), 3);
        assert_eq!(masked.to_text(4), 1, "inside the second mask: its start");
    }

    #[test]
    fn an_empty_text_masks_to_nothing() {
        let masked = MaskedText::new("", '•', None);
        assert_eq!(masked.shown(), "");
        assert_eq!((masked.to_shown(0), masked.to_text(0)), (0, 0));
    }

    #[test]
    fn caret_and_selection_move_to_drawn_offsets() {
        let masked = MaskedText::new("héllo", '•', None);
        let info = masked.shown_edit_info(TextEditInfo {
            caret: Some(lumina::CaretInfo {
                byte_offset: 3,
                color: lumina::Color::WHITE,
                width: 2.0,
                corner_radius: 1.0,
                height_padding: 2.0,
            }),
            selection: Some(lumina::SelectionInfo {
                anchor: 0,
                active: 3,
                color: lumina::Color::BLACK,
            }),
        });
        let bullet = '•'.len_utf8();
        assert_eq!(info.caret.map(|c| c.byte_offset), Some(2 * bullet));
        let selection = info.selection.expect("selection");
        assert_eq!((selection.anchor, selection.active), (0, 2 * bullet));
    }

    #[test]
    fn an_echoed_grapheme_is_drawn_in_clear() {
        // "pä!" with the ä (bytes 1..3) just typed.
        let masked = MaskedText::new("pä!", '•', Some(1..3));
        assert_eq!(masked.shown(), "•ä•");
        let bullet = '•'.len_utf8();
        for (text_offset, shown) in [(0, 0), (1, bullet), (3, bullet + 2), (4, 2 * bullet + 2)] {
            assert_eq!(masked.to_shown(text_offset), shown);
            assert_eq!(masked.to_text(shown), text_offset);
        }
    }

    #[test]
    fn an_echo_that_is_not_one_grapheme_masks_everything() {
        assert_eq!(MaskedText::new("abc", '•', Some(0..2)).shown(), "•••");
        assert_eq!(MaskedText::new("abc", '•', Some(5..6)).shown(), "•••");
    }
}

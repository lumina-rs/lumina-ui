//! The type ramp these panels read at.
//!
//! A tool palette is the case [`TextDensity::Compact`] exists for: it is dense
//! by intent, not by accident. Resolving every tier one step tighter lets the
//! panels keep choosing type by role — a tree row is chrome, a hint is a
//! caption — while still reading at the size a tool window needs. Without it
//! each site has to name a pixel, which is how these panels drifted to four
//! hand-picked sizes that no theme could move.

use lumina::View;

use crate::layout::Label;
use crate::theme::{Density, StyledText, TextDensity, TextMetrics, TextTier, Theme, ThemeContext};

/// The style of `tier` on `theme`'s ramp, one density step tighter.
pub(crate) fn tool_text(theme: &dyn Theme, tier: TextTier) -> TextMetrics {
    let density = Density {
        text: TextDensity::Compact,
        ..theme.density()
    };
    theme.type_scale().resolve(tier, &density)
}

/// Sets type from a tier of the tool ramp — the ambient theme's, one step
/// tighter. The devtools equivalent of `Label::tier` and `View::text_tier`.
pub(crate) trait ToolText {
    /// Applies `tier` at the tool ramp's density.
    fn tool_tier(self, tier: TextTier) -> Self;
}

impl ToolText for Label {
    fn tool_tier(self, tier: TextTier) -> Self {
        let style = tool_text(&*ThemeContext::current_theme(), tier);
        self.font_size(style.size)
            .weight(style.weight)
            .line_height(style.line_height)
    }
}

impl ToolText for View {
    fn tool_tier(self, tier: TextTier) -> Self {
        self.typography(tool_text(&*ThemeContext::current_theme(), tier))
    }
}

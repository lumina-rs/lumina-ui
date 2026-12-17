//! The themes an example app can switch between.
//!
//! One catalogue for every example that offers a theme picker, so the widget
//! gallery and the image viewer list the same themes in the same order and a
//! theme added to the crate is added to both at once.

use lumina::ColorScheme;

use crate::theme::{
    AdwaitaTheme, AquaTheme, BreezeTheme, DefaultTheme, EmberTheme, FrostedTheme, GlassTheme,
    ObsidianTheme, SolsticeTheme, Theme, ThemeContext, VistaTheme, Win11Theme,
};

/// Theme names, in cycle order. Every other item here indexes this.
///
/// High Contrast is absent on purpose: it is an accessibility setting the
/// user asks the system for, which [`ThemeContext::system`] follows, not a
/// design language to browse.
pub const THEME_NAMES: [&str; 15] = [
    "Default",
    "Frosted",
    "Obsidian",
    "Ember",
    "Solstice",
    "Glass",
    "Glass Dark",
    "Aqua",
    "Vista",
    "Windows 11",
    "Windows 11 Dark",
    "Breeze",
    "Breeze Dark",
    "Adwaita",
    "Adwaita Dark",
];

/// Number of available themes.
pub const THEME_COUNT: usize = THEME_NAMES.len();

/// Index of Frosted, the light theme the system scheme resolves to.
const FROSTED_THEME_INDEX: usize = 1;

/// Index of Obsidian, the dark theme the system scheme resolves to.
const OBSIDIAN_THEME_INDEX: usize = 2;

/// Index of the light Glass theme.
///
/// Backdrop blur over a flat background blurs to itself, so an example that
/// wants the effect visible paints a wallpaper behind this one.
pub const GLASS_THEME_INDEX: usize = 5;

/// Index of the dark Glass theme.
pub const GLASS_DARK_THEME_INDEX: usize = 6;

/// The theme an app starts on: the one [`ThemeContext::system`] would have
/// chosen for the operating system's color scheme.
pub fn system_theme_index() -> usize {
    if ColorScheme::detect().is_dark() {
        OBSIDIAN_THEME_INDEX
    } else {
        FROSTED_THEME_INDEX
    }
}

/// The index after `index`, wrapping — what a "cycle theme" shortcut steps to.
pub fn next_theme_index(index: usize) -> usize {
    (index + 1) % THEME_COUNT
}

/// Creates the theme at `index`, or Frosted for an index past the end.
pub fn make_theme(index: usize) -> Box<dyn Theme> {
    match index {
        0 => Box::new(DefaultTheme::new()),
        1 => Box::new(FrostedTheme::new()),
        2 => Box::new(ObsidianTheme::new()),
        3 => Box::new(EmberTheme::new()),
        4 => Box::new(SolsticeTheme::new()),
        5 => Box::new(GlassTheme::light()),
        6 => Box::new(GlassTheme::dark()),
        7 => Box::new(AquaTheme::new()),
        8 => Box::new(VistaTheme::new()),
        9 => Box::new(Win11Theme::new()),
        10 => Box::new(Win11Theme::dark()),
        11 => Box::new(BreezeTheme::new()),
        12 => Box::new(BreezeTheme::dark()),
        13 => Box::new(AdwaitaTheme::new()),
        14 => Box::new(AdwaitaTheme::dark()),
        _ => Box::new(FrostedTheme::new()),
    }
}

/// Makes the theme at `index` the ambient theme for every widget built after
/// this on the current thread.
///
/// The chosen theme fills both slots of the pair: a theme picked by name is
/// the theme, whatever the system's light or dark preference says.
pub fn install_theme(index: usize) {
    ThemeContext::set_current(ThemeContext::from_boxed(
        make_theme(index),
        make_theme(index),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_indices_name_their_themes() {
        assert_eq!(THEME_NAMES[FROSTED_THEME_INDEX], "Frosted");
        assert_eq!(THEME_NAMES[OBSIDIAN_THEME_INDEX], "Obsidian");
        assert_eq!(THEME_NAMES[GLASS_THEME_INDEX], "Glass");
        assert_eq!(THEME_NAMES[GLASS_DARK_THEME_INDEX], "Glass Dark");
    }

    /// `make_theme` matches on the index, so a name added to the list without
    /// an arm would silently build Frosted under the new name.
    #[test]
    fn every_name_builds_a_distinct_theme() {
        let signature = |index: usize| {
            let theme = make_theme(index);
            let colors = theme.colors();
            (colors.background, colors.surface, colors.primary)
        };
        let frosted = signature(FROSTED_THEME_INDEX);
        for (index, name) in THEME_NAMES.iter().enumerate() {
            if index != FROSTED_THEME_INDEX {
                assert!(signature(index) != frosted, "{name} builds Frosted");
            }
        }
    }

    #[test]
    fn cycling_wraps_to_where_it_began() {
        let mut index = FROSTED_THEME_INDEX;
        for _ in 0..THEME_COUNT {
            index = next_theme_index(index);
        }
        assert_eq!(index, FROSTED_THEME_INDEX);
    }
}

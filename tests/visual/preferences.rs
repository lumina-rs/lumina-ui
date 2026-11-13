//! Display preferences: an app's theme follows the colour scheme and the
//! contrast its user asks for.
//!
//! The runner has the UI follow its renderer's preferences, and the harness
//! its context's, so a scene built on the ambient theme is rendered here
//! under each preference and compared with the same scene built on the
//! theme that preference should pick.

use lumina::testing::{Fuzz, compare_renders};
use lumina::{ColorScheme, ContrastPreference, SystemPreferences, View};
use lumina_ui::layout::{hstack, label, vstack};
use lumina_ui::theme::{
    FrostedTheme, HighContrastTheme, ObsidianTheme, Space, Theme, ThemeContext,
};
use lumina_ui::widgets::{ButtonVariant, button, checkbox};

use crate::common::inspect::{assert_reads, page, srgb, style, text_color, text_view};
use crate::common::{harness, scenes};

const WIDTH: u32 = 360;
const HEIGHT: u32 = 200;

/// A settings card's worth of controls, every colour from the ambient theme.
fn appearance_controls() -> View {
    scenes::center_in_frame(
        vstack([
            label("Appearance").build(),
            checkbox(true, "Match the system").build(),
            hstack([
                button("Cancel").variant(ButtonVariant::Secondary).build(),
                button("Save").variant(ButtonVariant::Primary).build(),
            ])
            .gap(Space::Md)
            .build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
}

/// An app that sets no theme shows Frosted, Obsidian or high contrast in the
/// user's scheme, as its renderer's preferences ask. Each frame is the one
/// the picked theme draws when it is simply the app's theme, byte for byte,
/// and its page and primary button are that theme's.
#[test]
fn the_system_theme_follows_scheme_and_contrast() {
    type MakeTheme = fn() -> Box<dyn Theme>;
    let cases: [(&str, ColorScheme, ContrastPreference, MakeTheme); 4] = [
        (
            "follows_light",
            ColorScheme::Light,
            ContrastPreference::NoPreference,
            || Box::new(FrostedTheme::new()),
        ),
        (
            "follows_dark",
            ColorScheme::Dark,
            ContrastPreference::NoPreference,
            || Box::new(ObsidianTheme::new()),
        ),
        (
            "follows_light_more_contrast",
            ColorScheme::Light,
            ContrastPreference::More,
            || Box::new(HighContrastTheme::new()),
        ),
        (
            "follows_dark_more_contrast",
            ColorScheme::Dark,
            ContrastPreference::More,
            || Box::new(HighContrastTheme::dark()),
        ),
    ];
    for (name, color_scheme, contrast, picked) in cases {
        let mut harness = harness(WIDTH, HEIGHT);

        harness.set_preferences(SystemPreferences {
            color_scheme,
            contrast,
            ..SystemPreferences::default()
        });
        ThemeContext::set_current(ThemeContext::system());
        let followed = harness.render(name, appearance_controls()).expect("render");

        let theme = picked();
        let colors = theme.colors();
        assert_eq!(page(), colors.background, "{name}: the page");
        assert_reads(
            followed.pixel(0, 0),
            srgb(colors.background),
            0.5,
            "the frame's corner",
        );
        let save = text_view(&followed.tree, "Save");
        assert_eq!(
            Some(style(&followed.tree, save).background),
            theme.button().primary_background.or(Some(colors.primary)),
            "{name}: the primary button's fill"
        );
        assert_eq!(
            text_color(&followed.tree, "Appearance"),
            theme.label().color.unwrap_or(colors.text),
            "{name}: the label"
        );

        harness.set_preferences(SystemPreferences::default());
        ThemeContext::set_current(ThemeContext::from_boxed(picked(), picked()));
        let tree = harness.view_to_tree(appearance_controls()).expect("layout");
        let direct = harness.draw(&tree).expect("render");
        compare_renders(name, &direct, &followed.pixels, WIDTH, HEIGHT, Fuzz::EXACT)
            .expect("the followed theme is the picked one");
    }
}

/// An app that brought its own pair and no high-contrast themes keeps its
/// design when the user asks for more contrast, and still follows the
/// scheme.
#[test]
fn an_apps_own_pair_follows_the_scheme_and_keeps_its_design() {
    use lumina_ui::theme::{EmberTheme, SolsticeTheme};

    let mut harness = harness(WIDTH, HEIGHT);
    harness.set_preferences(SystemPreferences {
        color_scheme: ColorScheme::Dark,
        contrast: ContrastPreference::More,
        ..SystemPreferences::default()
    });
    ThemeContext::set_current(ThemeContext::new(SolsticeTheme::new(), EmberTheme::new()));
    let followed = harness
        .render("follows_own_pair_dark", appearance_controls())
        .expect("render");
    assert_eq!(page(), EmberTheme::new().colors().background);

    harness.set_preferences(SystemPreferences::default());
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let tree = harness.view_to_tree(appearance_controls()).expect("layout");
    let direct = harness.draw(&tree).expect("render");
    compare_renders(
        "follows_own_pair_dark",
        &direct,
        &followed.pixels,
        WIDTH,
        HEIGHT,
        Fuzz::EXACT,
    )
    .expect("the app's own dark theme");
}

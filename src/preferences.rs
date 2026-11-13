//! The user's display preferences, as the renderer drawing this thread's UI
//! holds them.
//!
//! A [`Renderer`] reads the system's colour scheme, motion, transparency and
//! contrast preferences and follows them while the app runs. Whatever owns
//! the renderer passes them on here once a frame with [`follow_renderer`]
//! (the app runner does), and everything in this crate that should respond
//! reads them from here: the ambient theme shows its light, dark or
//! high-contrast member, and screen transitions and presentations appear at
//! once under reduced motion.
//!
//! An app that chooses for its user, from an appearance menu or an
//! accessibility screen, sets [`PreferenceOverrides`] with
//! [`set_preference_overrides`]. They reach the renderer, so the engine's own
//! responses (a backdrop's solid fallback, presence animation) and the theme
//! act on one answer.

use std::cell::OnceCell;

use lumina::{PreferenceOverrides, Renderer, Signal, SystemPreferences};

thread_local! {
    static PREFERENCES: OnceCell<Signal<SystemPreferences>> = const { OnceCell::new() };
    static OVERRIDES: OnceCell<Signal<PreferenceOverrides>> = const { OnceCell::new() };
}

fn preferences_signal() -> Signal<SystemPreferences> {
    PREFERENCES.with(|cell| {
        cell.get_or_init(|| Signal::new(SystemPreferences::default()))
            .clone()
    })
}

fn overrides_signal() -> Signal<PreferenceOverrides> {
    OVERRIDES.with(|cell| {
        cell.get_or_init(|| Signal::new(PreferenceOverrides::default()))
            .clone()
    })
}

/// The display preferences in effect: the system's, with the app's
/// [overrides](set_preference_overrides) over them.
///
/// Reading them inside a build closure or an effect creates a reactive
/// dependency: it re-runs when a preference changes. Until a renderer has
/// been followed (a unit test, a view built before the app runs) every axis
/// reads as its default: light, with no preference for motion, transparency
/// or contrast.
///
/// # Example
///
/// ```ignore
/// let artwork = if lumina_ui::preferences().color_scheme.is_dark() {
///     "hero-dark.png"
/// } else {
///     "hero-light.png"
/// };
/// ```
pub fn preferences() -> SystemPreferences {
    preferences_signal().get()
}

/// [`preferences`] without the reactive dependency, for a read that decides
/// how something about to happen looks rather than what a build shows.
pub(crate) fn preferences_untracked() -> SystemPreferences {
    preferences_signal().get_untracked()
}

/// Whether motion is reduced: screen transitions and presentations appear at
/// once instead of animating.
pub(crate) fn reduces_motion() -> bool {
    preferences_untracked().motion.prefers_reduced()
}

/// Sets preferences over the system's, axis by axis: an appearance menu, an
/// in-app accessibility setting. An axis left `None` follows the system.
///
/// They take effect on the next frame, when the renderer takes them and
/// [`preferences`] reports the result.
///
/// # Example
///
/// ```ignore
/// use lumina::{ColorScheme, PreferenceOverrides};
///
/// // "Always dark", whatever the system says; the other axes keep following it.
/// lumina_ui::set_preference_overrides(PreferenceOverrides {
///     color_scheme: Some(ColorScheme::Dark),
///     ..lumina_ui::preference_overrides()
/// });
/// ```
pub fn set_preference_overrides(overrides: PreferenceOverrides) {
    overrides_signal().set(overrides);
}

/// The overrides [`set_preference_overrides`] set. A read inside a build
/// closure or an effect is a reactive dependency.
pub fn preference_overrides() -> PreferenceOverrides {
    overrides_signal().get()
}

/// Takes `preferences` as the preferences in effect.
///
/// For whatever draws without a [`Renderer`]: a headless context passes its
/// own (`HeadlessContext::preferences`). With a renderer, call
/// [`follow_renderer`] instead.
pub fn follow_preferences(preferences: SystemPreferences) {
    preferences_signal().set(preferences);
}

/// Brings this thread's UI in step with `renderer`: hands it the app's
/// [overrides](set_preference_overrides), then takes its preferences as the
/// ones in effect.
///
/// The app runner calls this every frame. A hand-written loop calls it once a
/// frame, before it builds or lays out; it costs two comparisons when nothing
/// changed.
pub fn follow_renderer(renderer: &mut Renderer<'_>) {
    renderer.set_preference_overrides(overrides_signal().get_untracked());
    follow_preferences(renderer.preferences());
}

/// Takes `on_renderer`, overrides set on the renderer directly, as the
/// app's, unless the app has already set some here: `on_setup` hands the app
/// the renderer, and an override made there would otherwise be replaced by
/// the next [`follow_renderer`].
#[cfg(any(feature = "app-runner", test))]
pub(crate) fn adopt_renderer_overrides(on_renderer: PreferenceOverrides) {
    let signal = overrides_signal();
    if signal.get_untracked() == PreferenceOverrides::default() {
        signal.set(on_renderer);
    }
}

/// Sets the preferences in effect for a test and restores the defaults when
/// dropped: the test harness reuses threads, and these are thread-local.
#[cfg(test)]
pub(crate) struct FollowedPreferences;

#[cfg(test)]
impl FollowedPreferences {
    pub(crate) fn new(preferences: SystemPreferences) -> Self {
        follow_preferences(preferences);
        Self
    }

    /// Every axis at its default but motion, which is reduced.
    pub(crate) fn reduced_motion() -> Self {
        Self::new(SystemPreferences {
            motion: lumina::MotionPreference::Reduce,
            ..SystemPreferences::default()
        })
    }
}

#[cfg(test)]
impl Drop for FollowedPreferences {
    fn drop(&mut self) {
        follow_preferences(SystemPreferences::default());
        set_preference_overrides(PreferenceOverrides::default());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use lumina::{ColorScheme, ContrastPreference, Effect, MotionPreference};

    use super::*;

    const DARK_REDUCED: SystemPreferences = SystemPreferences {
        color_scheme: ColorScheme::Dark,
        motion: MotionPreference::Reduce,
        transparency: lumina::TransparencyPreference::NoPreference,
        contrast: ContrastPreference::More,
    };

    #[test]
    fn nothing_followed_reads_as_the_defaults() {
        let _restore = FollowedPreferences::new(SystemPreferences::default());
        assert_eq!(preferences(), SystemPreferences::default());
        assert_eq!(preference_overrides(), PreferenceOverrides::default());
        assert!(!reduces_motion());
    }

    #[test]
    fn followed_preferences_are_the_ones_in_effect() {
        let _restore = FollowedPreferences::new(DARK_REDUCED);
        assert_eq!(preferences(), DARK_REDUCED);
        assert!(reduces_motion());
    }

    #[test]
    fn a_build_that_reads_the_preferences_reruns_when_one_changes() {
        let _restore = FollowedPreferences::new(SystemPreferences::default());
        let runs = Rc::new(Cell::new(0));
        let seen = Rc::new(Cell::new(SystemPreferences::default()));
        let _effect = Effect::new({
            let (runs, seen) = (runs.clone(), seen.clone());
            move || {
                seen.set(preferences());
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);

        follow_preferences(DARK_REDUCED);
        assert_eq!(runs.get(), 2, "a change re-runs the build");
        assert_eq!(seen.get(), DARK_REDUCED);

        follow_preferences(DARK_REDUCED);
        assert_eq!(runs.get(), 2, "the same preferences again re-run nothing");
    }

    #[test]
    fn an_untracked_read_makes_no_dependency() {
        let _restore = FollowedPreferences::new(SystemPreferences::default());
        let runs = Rc::new(Cell::new(0));
        let _effect = Effect::new({
            let runs = runs.clone();
            move || {
                let _ = reduces_motion();
                runs.set(runs.get() + 1);
            }
        });
        follow_preferences(DARK_REDUCED);
        assert_eq!(runs.get(), 1);
    }

    #[test]
    fn an_override_made_on_the_renderer_is_adopted_unless_the_app_set_its_own() {
        let _restore = FollowedPreferences::new(SystemPreferences::default());
        let on_renderer = PreferenceOverrides {
            contrast: Some(ContrastPreference::More),
            ..PreferenceOverrides::default()
        };
        adopt_renderer_overrides(on_renderer);
        assert_eq!(preference_overrides(), on_renderer);

        let here = PreferenceOverrides {
            color_scheme: Some(ColorScheme::Dark),
            ..PreferenceOverrides::default()
        };
        set_preference_overrides(here);
        adopt_renderer_overrides(on_renderer);
        assert_eq!(preference_overrides(), here, "the app's own stand");
    }

    #[test]
    fn overrides_wait_for_a_renderer_to_take_them() {
        let _restore = FollowedPreferences::new(SystemPreferences::default());
        let overrides = PreferenceOverrides {
            motion: Some(MotionPreference::Reduce),
            ..PreferenceOverrides::default()
        };
        set_preference_overrides(overrides);
        assert_eq!(preference_overrides(), overrides);
        assert!(
            !reduces_motion(),
            "the renderer holds the preferences in effect, and none has answered"
        );
    }
}

//! Error-state content pattern.
//!
//! A centered error icon + message + optional retry button, shown when a view
//! holds a recoverable error instead of its content — a failed fetch, a parse
//! error, a dropped connection.
//!
//! # This is a presentational error state, not a catch
//!
//! A true *error boundary* — one that catches a panic or error raised while a
//! subtree builds and swaps in a fallback — cannot be built at the widget tier.
//! A lumina `View` is a value, not a running computation lumina-ui can wrap in a
//! recover point; catching a failure mid-build, unwinding the partial tree, and
//! substituting a fallback would require the **engine** to run view closures
//! inside a recovery scope and expose the failure to a handler. That primitive
//! does not exist, and faking it here (e.g. catching `panic!` across an FFI-free
//! boundary and hoping the reactive graph is still consistent) would be a
//! workaround, not a boundary.
//!
//! So this is the honest, useful half: a widget the app renders when it *holds*
//! an error — typically bound to a `Signal<Option<AppError>>` — offering the
//! user a way back. When the engine grows a real recovery scope, an
//! `error_boundary(|| subtree)` catching combinator can layer on top of this
//! same presentation.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::error_state;
//!
//! if let Some(err) = error.get() {
//!     error_state("Couldn't load messages")
//!         .description(err.to_string())
//!         .retry("Try again", move || reload())
//!         .build()
//! } else {
//!     inbox()
//! }
//! ```
//!
//! Like [`empty_state`](crate::widgets::empty_state), this fills and centers
//! within its parent, so it needs a height-bounded parent to center in.

use lumina::{Role, View};

use super::empty_state::{MESSAGE_ICON_SIZE, MessageAction, centered_message};
use crate::WidgetIcons;
use crate::theme::ThemeContext;
use crate::widgets::{ButtonVariant, IconSource, icon};

/// Builder for the [`error_state`] widget.
pub struct ErrorState {
    title: String,
    description: Option<String>,
    icon: Option<IconSource>,
    retry: Option<MessageAction>,
}

/// Creates an error-state placeholder with the given headline message.
///
/// Add a `description` (often the underlying error text) and a `retry` action,
/// then `build()`. See the [module docs](self) on why this is a presentational
/// state rather than a catching boundary.
pub fn error_state(title: impl Into<String>) -> ErrorState {
    ErrorState {
        title: title.into(),
        description: None,
        icon: None,
        retry: None,
    }
}

impl ErrorState {
    /// Sets the description line under the headline — a good place for the
    /// underlying error's message.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Overrides the default error icon.
    ///
    /// By default an error state shows the theme's error glyph tinted with the
    /// error color; supply your own [`IconSource`] to change it.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Adds a retry button — the recovery path out of the error.
    pub fn retry(mut self, label: impl Into<String>, on_retry: impl Fn() + 'static) -> Self {
        self.retry = Some(MessageAction {
            label: label.into(),
            variant: ButtonVariant::Primary,
            on_click: Box::new(on_retry),
        });
        self
    }

    /// Builds the error state into a [`View`].
    pub fn build(self) -> View {
        let error_color = ThemeContext::current_theme().colors().error;
        let source = self.icon.unwrap_or_else(default_error_icon);
        let icon = icon(source)
            .size(MESSAGE_ICON_SIZE)
            .color(error_color)
            .build();
        centered_message(
            Some(icon),
            &self.title,
            self.description.as_deref(),
            self.retry,
            Role::Alert,
        )
    }
}

impl From<ErrorState> for View {
    fn from(state: ErrorState) -> Self {
        state.build()
    }
}

/// The default error icon: the icon set's `error` SVG, falling back to a
/// glyph (⊗) on builds without an icon set (no `svg` feature, no override).
fn default_error_icon() -> IconSource {
    match WidgetIcons::current() {
        Some(icons) => icons.error,
        None => IconSource::glyph('\u{2297}'),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_state_minimal_builds() {
        let view = error_state("Something went wrong").build();
        let _ = view.id();
    }

    #[test]
    fn error_state_full_builds() {
        let view = error_state("Couldn't load")
            .description("Network unreachable.")
            .retry("Try again", || {})
            .build();
        let _ = view.id();
    }

    #[test]
    fn error_state_default_icon_matches_build_features() {
        // svg builds always have the built-in set (no loading step); only
        // no-svg builds fall back to the glyph.
        #[cfg(feature = "svg")]
        assert!(matches!(default_error_icon(), IconSource::Svg(_)));
        #[cfg(not(feature = "svg"))]
        assert!(matches!(default_error_icon(), IconSource::Glyph(_)));
    }
}

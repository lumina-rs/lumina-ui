//! Navigation runtime: a route-driven screen stack and per-entry state.
//!
//! [`NavigationStack`] renders the top of a [`NavPath`] as the live screen and
//! owns back behavior; [`NavPath`] is the pure, observable history model; and
//! [`EntryScope`] gives each entry state that outlives its rebuilds but is
//! bounded to its time on the stack.
//!
//! Navigation (page-to-page history) and [presentation](crate::overlay)
//! (sheets / drawers / modals over the current page) are independent layers
//! that compose: a stack renders the page, presentations layer on top.

mod path;
mod scope;
mod stack;

pub use path::{NavEntry, NavPath, PopAttempt, PopSource};
pub use scope::EntryScope;
pub use stack::{NavTransition, NavTransitionSpec, NavigationStack};

// Internal: discovered by the overlay resolver to drive screen transitions.
#[cfg(feature = "overlays")]
pub(crate) use stack::NavTransitionRegistration;
// Production code only field-accesses the interactive payload through the
// registration; naming the type is a test-only need.
#[cfg(all(feature = "overlays", test))]
pub(crate) use stack::InteractiveDrive;

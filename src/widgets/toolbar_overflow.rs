//! What a toolbar shows when there is not room for all of it.
//!
//! A bar that is out of room today draws its items over each other. With an
//! overflow it gives way instead: the items that fit stay, the rest fold into
//! a trailing ⋯ menu, and nothing is lost.
//!
//! The decision is arithmetic over measured widths — [`fit`] — and it is kept
//! apart from the building so it can be read, and tested, as the arithmetic it
//! is.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use lumina::Signal;

use crate::Viewport;

/// What gives way first when a bar runs out of room.
///
/// Lowest folds first; within one priority the item nearest the trailing end
/// folds first, since that is the end the ⋯ takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[non_exhaustive]
pub enum ToolbarPriority {
    /// Folds first: a readout, a count — what a reader can do without.
    Low,
    /// The default.
    #[default]
    Normal,
    /// Folds last: the control the bar is there for.
    High,
}

/// A bar's measurements, held by the app so they outlive its builds.
///
/// The widths come back from layout one frame later, so they have to live
/// somewhere a build does not create: a signal made during a build is reset by
/// the next one, and the bar would fold and unfold forever.
///
/// ```ignore
/// struct AppState {
///     library_bar: ToolbarOverflow,
/// }
///
/// toolbar(items).overflow(&state.library_bar).build()
/// ```
#[derive(Clone)]
pub struct ToolbarOverflow {
    /// The key the bar's own view carries, so its width can be measured.
    key: Rc<str>,
    /// The bar's laid-out size.
    width: Signal<Viewport>,
    /// One measured size per item slot, grown as the bar gains items. Slots
    /// are addressed by position, which is what keeps a width with its item
    /// across rebuilds.
    slots: Rc<RefCell<Vec<Signal<Viewport>>>>,
}

impl std::fmt::Debug for ToolbarOverflow {
    /// The key and what has been measured; the signals behind them say
    /// nothing a reader of a debug line wants.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolbarOverflow")
            .field("key", &self.key)
            .field("width", &self.width.get_untracked().width)
            .field("slots", &self.slots.borrow().len())
            .finish()
    }
}

impl Default for ToolbarOverflow {
    fn default() -> Self {
        Self::new()
    }
}

/// Numbers the bars, so each one's key is its own for as long as its state
/// lives. A build counter is the wrong source: it restarts every frame, while
/// these have to outlast every build.
static NEXT_BAR: AtomicU64 = AtomicU64::new(0);

impl ToolbarOverflow {
    /// Fresh measurements for one bar. Hold it in app state, one per bar.
    pub fn new() -> Self {
        let id = NEXT_BAR.fetch_add(1, Ordering::Relaxed);
        Self {
            key: Rc::from(format!("toolbar-overflow-{id}").as_str()),
            width: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            slots: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// The key the bar's view carries.
    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    /// The bar's measured width; zero until a layout has happened.
    pub(crate) fn measured_width(&self) -> f32 {
        self.width.get().width
    }

    /// Registers the bar and its `count` slots for measurement, and returns
    /// each slot's key and the width last measured for it.
    pub(crate) fn slots(&self, count: usize) -> Vec<(String, f32)> {
        crate::register_measured_size(self.key.to_string(), &self.width);

        let mut slots = self.slots.borrow_mut();
        while slots.len() < count {
            slots.push(Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }));
        }
        slots
            .iter()
            .take(count)
            .enumerate()
            .map(|(index, signal)| {
                let key = slot_key(&self.key, index);
                crate::register_measured_size(key.clone(), signal);
                (key, signal.get().width)
            })
            .collect()
    }
}

/// The key of the view wrapping slot `index` of the bar keyed `bar`.
pub(crate) fn slot_key(bar: &str, index: usize) -> String {
    format!("{bar}-slot-{index}")
}

/// One item as the fit decision sees it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slot {
    /// Measured width, or zero before the first layout.
    pub(crate) width: f32,
    pub(crate) priority: ToolbarPriority,
    /// Whether this item can fold at all. A custom view cannot: the bar knows
    /// nothing about it, so it has no menu form to fold into.
    pub(crate) foldable: bool,
    /// Whether folding it puts something in the ⋯ menu. A readout does not:
    /// it folds away entirely, so a bar that folded only readouts needs no ⋯
    /// — and must not grow one, since it would open on nothing.
    pub(crate) in_menu: bool,
    /// Whether this item is a separator, which is not folded on its own but
    /// disappears when it would sit at an edge or beside another.
    pub(crate) separator: bool,
}

/// Which slots the bar shows and which fold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fit {
    /// Per slot: whether it folded out of the bar.
    pub(crate) folded: Vec<bool>,
    /// Per slot: whether a separator collapsed, which is neither shown nor
    /// offered in the menu.
    pub(crate) collapsed: Vec<bool>,
    /// Whether the ⋯ button is in the bar.
    pub(crate) show_more: bool,
}

/// Decides what fits in `available` logical pixels.
///
/// Before the first layout nothing has been measured and `available` is zero:
/// everything shows, and the frame after is right. That is the same one-frame
/// seed a measured grid takes to settle on its column count.
pub(crate) fn fit(slots: &[Slot], available: f32, gap: f32, more_width: f32) -> Fit {
    let mut folded = vec![false; slots.len()];
    if available <= 0.0 || slots.is_empty() {
        return Fit {
            collapsed: collapse_separators(slots, &folded),
            folded,
            show_more: false,
        };
    }

    // Fold order: lowest priority first, and within a priority the item
    // nearest the trailing end, since the ⋯ takes that end.
    let mut order: Vec<usize> = slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.foldable && !slot.separator)
        .map(|(index, _)| index)
        .collect();
    order.sort_by_key(|&index| (slots[index].priority, std::cmp::Reverse(index)));

    let mut next = 0;
    loop {
        let collapsed = collapse_separators(slots, &folded);
        let needs_menu = menu_needed(slots, &folded);
        if row_width(
            slots,
            &folded,
            &collapsed,
            gap,
            needs_menu.then_some(more_width),
        ) <= available
        {
            return Fit {
                folded,
                collapsed,
                show_more: needs_menu,
            };
        }
        match order.get(next) {
            Some(&index) => {
                folded[index] = true;
                next += 1;
            }
            // Everything that can fold has folded and it still does not fit.
            // The bar overflows rather than dropping what it cannot fold —
            // degrading, never hiding a control with nowhere else to be.
            None => {
                let collapsed = collapse_separators(slots, &folded);
                let show_more = menu_needed(slots, &folded);
                return Fit {
                    folded,
                    collapsed,
                    show_more,
                };
            }
        }
    }
}

/// Whether anything folded has a form to offer in the ⋯ menu.
fn menu_needed(slots: &[Slot], folded: &[bool]) -> bool {
    slots
        .iter()
        .enumerate()
        .any(|(index, slot)| slot.in_menu && folded.get(index).copied().unwrap_or(false))
}

/// The width of the items still in the bar, with the gaps between them and the
/// ⋯ button when there is one.
fn row_width(
    slots: &[Slot],
    folded: &[bool],
    collapsed: &[bool],
    gap: f32,
    more_width: Option<f32>,
) -> f32 {
    let mut width = 0.0;
    let mut count = 0usize;
    for (index, slot) in slots.iter().enumerate() {
        if folded.get(index).copied().unwrap_or(false)
            || collapsed.get(index).copied().unwrap_or(false)
        {
            continue;
        }
        width += slot.width;
        count += 1;
    }
    if let Some(more) = more_width {
        width += more;
        count += 1;
    }
    width + gap * count.saturating_sub(1) as f32
}

/// Marks the separators that have nothing left to separate: one at either end
/// of what remains, and one beside another.
fn collapse_separators(slots: &[Slot], folded: &[bool]) -> Vec<bool> {
    let mut collapsed = vec![false; slots.len()];
    let mut last_kept: Option<usize> = None;
    for (index, slot) in slots.iter().enumerate() {
        if folded.get(index).copied().unwrap_or(false) {
            continue;
        }
        if !slot.separator {
            last_kept = Some(index);
            continue;
        }
        // A separator with nothing before it, or with a separator before it,
        // separates nothing.
        match last_kept {
            Some(previous) if !slots[previous].separator => last_kept = Some(index),
            _ => collapsed[index] = true,
        }
    }
    // And one with nothing after it.
    for index in (0..slots.len()).rev() {
        if folded.get(index).copied().unwrap_or(false) || collapsed[index] {
            continue;
        }
        if slots[index].separator {
            collapsed[index] = true;
        } else {
            break;
        }
    }
    collapsed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(width: f32, priority: ToolbarPriority) -> Slot {
        Slot {
            width,
            priority,
            foldable: true,
            in_menu: true,
            separator: false,
        }
    }

    /// A readout: it folds, but to nothing — there is no menu row for it.
    fn readout(width: f32) -> Slot {
        Slot {
            width,
            priority: ToolbarPriority::Low,
            foldable: true,
            in_menu: false,
            separator: false,
        }
    }

    fn separator() -> Slot {
        Slot {
            width: 9.0,
            priority: ToolbarPriority::Normal,
            foldable: false,
            in_menu: true,
            separator: true,
        }
    }

    fn fixed(width: f32) -> Slot {
        Slot {
            width,
            priority: ToolbarPriority::Normal,
            foldable: false,
            in_menu: false,
            separator: false,
        }
    }

    /// Before the first layout there is no width to fit into, so the bar shows
    /// everything and corrects itself on the next frame.
    #[test]
    fn nothing_folds_before_anything_is_measured() {
        let slots = [slot(100.0, ToolbarPriority::Normal); 4];
        let fit = fit(&slots, 0.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false; 4]);
        assert!(!fit.show_more);
    }

    #[test]
    fn nothing_folds_when_everything_fits() {
        let slots = [slot(100.0, ToolbarPriority::Normal); 3];
        // 3 × 100 + 2 gaps of 8 = 316
        let fit = fit(&slots, 316.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false; 3]);
        assert!(!fit.show_more);
    }

    /// One pixel narrower than a fit, and the bar gives way: the trailing item
    /// folds and the ⋯ appears in its place.
    #[test]
    fn one_pixel_short_folds_the_trailing_item() {
        let slots = [slot(100.0, ToolbarPriority::Normal); 3];
        let fit = fit(&slots, 315.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, false, true]);
        assert!(fit.show_more);
    }

    /// Priority outranks position: a low-priority readout at the front folds
    /// before a normal button at the end.
    #[test]
    fn the_lowest_priority_folds_first_wherever_it_sits() {
        let slots = [
            slot(100.0, ToolbarPriority::Low),
            slot(100.0, ToolbarPriority::Normal),
            slot(100.0, ToolbarPriority::High),
        ];
        let fit = fit(&slots, 315.0, 8.0, 30.0);
        assert_eq!(fit.folded, [true, false, false]);
    }

    /// Within one priority the trailing item goes first.
    #[test]
    fn within_a_priority_the_trailing_item_folds_first() {
        let slots = [slot(100.0, ToolbarPriority::Normal); 4];
        // Room for two items and the ⋯: 100 + 100 + 30 + 2 gaps = 246.
        let fit = fit(&slots, 246.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, false, true, true]);
    }

    /// A custom view has no menu form, so it cannot fold — the bar folds what
    /// it can around it.
    #[test]
    fn what_cannot_fold_stays() {
        let slots = [
            fixed(200.0),
            slot(100.0, ToolbarPriority::Normal),
            slot(100.0, ToolbarPriority::Normal),
        ];
        let fit = fit(&slots, 250.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, true, true]);
        assert!(fit.show_more);
    }

    /// A bar narrower than what cannot fold overflows rather than hiding a
    /// control that has nowhere to go.
    #[test]
    fn a_bar_too_narrow_for_its_fixed_items_degrades() {
        let slots = [fixed(400.0), slot(100.0, ToolbarPriority::Normal)];
        let fit = fit(&slots, 120.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, true]);
        assert!(fit.show_more, "what could fold, folded");
    }

    /// A separator whose neighbour folded is separating nothing.
    #[test]
    fn a_separator_collapses_at_an_edge() {
        let slots = [
            slot(100.0, ToolbarPriority::Normal),
            separator(),
            slot(100.0, ToolbarPriority::Low),
        ];
        let fit = fit(&slots, 150.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, false, true]);
        assert_eq!(fit.collapsed, [false, true, false], "trailing separator");
    }

    #[test]
    fn a_separator_beside_another_collapses() {
        let slots = [
            slot(50.0, ToolbarPriority::Normal),
            separator(),
            slot(100.0, ToolbarPriority::Low),
            separator(),
            slot(50.0, ToolbarPriority::Normal),
        ];
        // 170 leaves room for the two remaining items, one separator and the
        // ⋯ — enough that only the low-priority item folds.
        let fit = fit(&slots, 170.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, false, true, false, false]);
        assert_eq!(
            fit.collapsed,
            [false, false, false, true, false],
            "the two separators that met collapse to one"
        );
    }

    /// A leading separator has nothing before it.
    #[test]
    fn a_leading_separator_collapses() {
        let slots = [separator(), slot(100.0, ToolbarPriority::Normal)];
        let fit = fit(&slots, 300.0, 8.0, 30.0);
        assert_eq!(fit.collapsed, [true, false]);
    }

    /// A bar that folded only a readout grows no ⋯: the menu would open on
    /// nothing, and the room the button takes could be the reason the readout
    /// had to go.
    #[test]
    fn folding_only_a_readout_needs_no_menu() {
        let slots = [slot(100.0, ToolbarPriority::Normal), readout(100.0)];
        let fit = fit(&slots, 150.0, 8.0, 30.0);
        assert_eq!(fit.folded, [false, true]);
        assert!(!fit.show_more);
    }
}

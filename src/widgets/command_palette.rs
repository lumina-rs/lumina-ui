//! Command palette overlay widget (`⌘K` / `Ctrl+K`) with fuzzy filtering,
//! matched-character highlighting, grouped commands, and keyboard navigation.
//!
//! Provides [`command_palette`], [`CommandItem`], [`CommandPaletteState`], and
//! [`fuzzy_match`] so desktop and web apps can expose searchable actions,
//! navigation jumps, or [`ActionRegistry`](crate::ActionRegistry) commands in a
//! few lines of code.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Signal;
//! use lumina_ui::prelude::*;
//!
//! let open = Signal::new(false);
//! let items = vec![
//!     CommandItem::new("file.export", "Export Project")
//!         .category("File")
//!         .shortcut("⌘E"),
//!     CommandItem::new("view.theme", "Toggle Dark Mode")
//!         .category("View")
//!         .keywords(["dark", "light", "appearance"]),
//! ];
//!
//! let overlay = command_palette(&open, items)
//!     .on_select(|id| {
//!         // run the chosen command
//!     })
//!     .build();
//! ```

use std::ops::Range;
use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, FontWeight, JustifyContent, Key, KeyEvent,
    Overflow, Radius, RichText, Role, Signal, Style, StyleOverride, TextOverflow, TextSpan, View,
};

use crate::icons::WidgetIcons;
use crate::layout::divider;
use crate::overlay::{Modal, ModalBackdrop};
use crate::theme::{
    ShadowLevel, Space, StyledText, TextMetrics, TextTier, Theme, ThemeContext, accessible_ink,
};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::panel::panel;
use crate::widgets::rich_label::rich_label;
use crate::widgets::scroll_controller::ScrollState;
use crate::widgets::scroll_view::scroll_view;
use crate::widgets::text_input::{TextFieldState, text_input};
use crate::widgets::uncontrolled_slot_key;

/// Maximum number of recent command IDs retained by [`CommandPaletteState`].
const MAX_RECENT_ITEMS: usize = 8;

/// Default logical width of the command palette dialog.
const DEFAULT_PALETTE_WIDTH: f32 = 560.0;

/// Default maximum logical height of the scrollable results list.
const DEFAULT_RESULTS_MAX_HEIGHT: f32 = 360.0;

/// Estimated row height in logical pixels used to keep keyboard-highlighted
/// items scrolled into view.
const ESTIMATED_ROW_HEIGHT: f32 = 38.0;

/// Estimated category header height in logical pixels.
const ESTIMATED_HEADER_HEIGHT: f32 = 26.0;

// =============================================================================
// Fuzzy Matching
// =============================================================================

/// Result of a case-insensitive subsequence match from [`fuzzy_match`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FuzzyMatch {
    /// Higher scores indicate stronger matches (exact > prefix > word boundary >
    /// consecutive runs > scattered matches).
    pub score: i32,
    /// Merged UTF-8 byte ranges in the original candidate string corresponding
    /// to matched characters.
    pub ranges: Vec<Range<usize>>,
}

/// Performs case-insensitive Unicode-safe subsequence matching of `query`
/// against `candidate`.
///
/// Returns `Some(FuzzyMatch)` with a ranking score and merged byte ranges in
/// `candidate` suitable for highlight spans, or `None` if `query` is not a
/// subsequence of `candidate`. An empty or whitespace-only `query` matches with
/// score `0` and empty ranges.
pub fn fuzzy_match(query: &str, candidate: &str) -> Option<FuzzyMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Some(FuzzyMatch {
            score: 0,
            ranges: Vec::new(),
        });
    }

    let query_chars: Vec<char> = trimmed.chars().flat_map(char::to_lowercase).collect();
    if query_chars.is_empty() {
        return Some(FuzzyMatch {
            score: 0,
            ranges: Vec::new(),
        });
    }

    // Track original char boundaries alongside lowered characters so returned
    // byte ranges always slice `candidate` on valid UTF-8 boundaries.
    let mut cand_chars: Vec<(char, usize, usize, bool)> = Vec::with_capacity(candidate.len());
    let mut prev_orig: Option<char> = None;
    for (byte_start, ch) in candidate.char_indices() {
        let byte_end = byte_start + ch.len_utf8();
        let is_boundary = match prev_orig {
            None => true,
            Some(prev) => {
                matches!(prev, ' ' | '-' | '_' | '/' | ':' | '.' | '>')
                    || (prev.is_lowercase() && ch.is_uppercase())
            }
        };
        for lower in ch.to_lowercase() {
            cand_chars.push((lower, byte_start, byte_end, is_boundary));
        }
        prev_orig = Some(ch);
    }

    let mut q_idx = 0usize;
    let mut score: i32 = 0;
    let mut consecutive: i32 = 0;
    let mut last_match_idx: Option<usize> = None;
    let mut raw_ranges: Vec<Range<usize>> = Vec::with_capacity(query_chars.len());

    for (c_idx, &(c_ch, byte_start, byte_end, is_boundary)) in cand_chars.iter().enumerate() {
        if q_idx >= query_chars.len() {
            break;
        }
        if c_ch == query_chars[q_idx] {
            if last_match_idx == Some(c_idx.saturating_sub(1)) {
                consecutive += 1;
                score += 12 + (consecutive * 3).min(18);
            } else {
                consecutive = 0;
                score += 4;
            }
            if is_boundary {
                score += 16;
            }
            if c_idx == 0 {
                score += 20;
            }
            if let Some(last) = raw_ranges.last_mut()
                && last.end >= byte_start
            {
                last.end = last.end.max(byte_end);
            } else {
                raw_ranges.push(byte_start..byte_end);
            }
            last_match_idx = Some(c_idx);
            q_idx += 1;
        }
    }

    if q_idx < query_chars.len() {
        return None;
    }

    // Bonus for exact or prefix matches; gentle length penalty breaks ties in
    // favor of concise labels.
    if cand_chars.len() == query_chars.len() {
        score += 100;
    } else if raw_ranges.first().is_some_and(|r| r.start == 0)
        && raw_ranges.len() == 1
        && raw_ranges[0].end >= trimmed.len()
    {
        score += 40;
    }
    let extra = cand_chars.len().saturating_sub(query_chars.len()) as i32;
    score -= extra.min(40);

    Some(FuzzyMatch {
        score,
        ranges: raw_ranges,
    })
}

/// Builds a [`RichText`] highlighting `ranges` in `accent_color` and Bold
/// weight over `base_text`.
fn highlighted_rich_text(text: &str, ranges: &[Range<usize>], accent_color: Color) -> RichText {
    if ranges.is_empty() {
        return RichText::new().text(text);
    }
    let mut rich = RichText::new();
    let mut cursor = 0usize;
    for range in ranges {
        let start = range.start.min(text.len());
        let end = range.end.min(text.len());
        if start > cursor
            && let Some(plain) = text.get(cursor..start)
        {
            rich = rich.text(plain);
        }
        if end > start
            && let Some(matched) = text.get(start..end)
        {
            let span =
                TextSpan::new(matched).style(lumina::SpanStyle::new().color(accent_color).bold());
            rich = rich.push(span);
        }
        cursor = cursor.max(end);
    }
    if cursor < text.len()
        && let Some(tail) = text.get(cursor..)
    {
        rich = rich.text(tail);
    }
    rich
}

// =============================================================================
// CommandItem
// =============================================================================

/// A single actionable entry in a [`CommandPalette`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CommandItem {
    /// Stable identifier passed to [`CommandPalette::on_select`].
    pub id: String,
    /// Primary display label shown in the palette row.
    pub label: String,
    /// Optional section/category heading (e.g., `"File"`, `"View"`, `"Screens"`).
    pub category: Option<String>,
    /// Optional secondary description displayed beside or beneath the label.
    pub subtitle: Option<String>,
    /// Optional pre-formatted keyboard shortcut badge (e.g., `"⌘S"`).
    pub shortcut: Option<String>,
    /// Optional leading icon rendered beside the label.
    pub icon: Option<IconSource>,
    /// Extra search terms matched against the query without cluttering the label.
    pub keywords: Vec<String>,
    /// Disabled items remain visible for discoverability but cannot be selected.
    pub disabled: bool,
}

impl CommandItem {
    /// Creates a new command item with the given `id` and display `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            category: None,
            subtitle: None,
            shortcut: None,
            icon: None,
            keywords: Vec::new(),
            disabled: false,
        }
    }

    /// Assigns a section category heading to group related commands.
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    /// Adds a muted subtitle shown beside the command label.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Attaches a formatted keyboard shortcut hint (e.g. `"⌘K"` or `"Ctrl+K"`).
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Attaches a formatted shortcut if `Some`.
    pub fn shortcut_opt(mut self, shortcut: Option<String>) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// Attaches a leading icon rendered to the left of the command label.
    pub fn icon(mut self, icon: IconSource) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Adds a single extra search keyword.
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keywords.push(keyword.into());
        self
    }

    /// Adds multiple extra search keywords.
    pub fn keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords.extend(keywords.into_iter().map(Into::into));
        self
    }

    /// Marks the command as disabled (visible, skipped by keyboard navigation).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Builds a [`CommandItem`] from an [`ActionBinding`](crate::ActionBinding),
    /// using `binding.id.0` as the command `id`, `binding.display_name` as the
    /// label, `binding.category` as the section, and the live user-remapped
    /// shortcut formatted for the current platform.
    #[cfg(feature = "app-runner")]
    pub fn from_action(binding: &crate::ActionBinding) -> Self {
        let mut item = Self::new(binding.id.0, binding.display_name.clone());
        if !binding.category.is_empty() {
            item = item.category(binding.category.clone());
        }
        if let Some(ref sc) = binding.current_shortcut {
            item = item.shortcut(sc.display());
        }
        item
    }

    /// Builds a list of [`CommandItem`]s from every binding in `registry`.
    ///
    /// Reading `registry.revision().get()` inside a reactive build or
    /// `component(...)` keeps shortcut badges live whenever keybindings change.
    #[cfg(feature = "app-runner")]
    pub fn from_registry(registry: &crate::ActionRegistry) -> Vec<Self> {
        let _ = registry.revision().get();
        registry.bindings().iter().map(Self::from_action).collect()
    }
}

// =============================================================================
// CommandPaletteState
// =============================================================================

/// Persistent reactive state for a [`CommandPalette`].
///
/// Optional: calling [`command_palette(&open, items)`] without `.state(...)`
/// automatically allocates and reuses a scoped `CommandPaletteState` across
/// rebuilds. Pass an explicit state when you want to inspect the query, reset
/// state programmatically, or preserve recent command selections.
#[derive(Clone)]
pub struct CommandPaletteState {
    query: TextFieldState,
    highlighted: Signal<usize>,
    scroll: Signal<ScrollState>,
    recent_ids: Signal<Vec<String>>,
}

impl Default for CommandPaletteState {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandPaletteState {
    /// Creates fresh command palette state with an empty query.
    pub fn new() -> Self {
        Self {
            query: TextFieldState::new(""),
            highlighted: Signal::new(0),
            scroll: Signal::new(ScrollState::new()),
            recent_ids: Signal::new(Vec::new()),
        }
    }

    /// Clears the search query, resets highlight to the first item, and scrolls
    /// back to the top.
    pub fn reset(&self) {
        self.query.set("");
        self.highlighted.set(0);
        self.scroll.update(|s| s.scroll_to(0.0, false));
    }

    /// Returns the search input's [`TextFieldState`].
    pub fn query(&self) -> &TextFieldState {
        &self.query
    }

    /// Returns the currently highlighted filtered-item index.
    pub fn highlighted(&self) -> usize {
        self.highlighted.get()
    }

    /// Sets the highlighted filtered-item index.
    pub fn set_highlighted(&self, index: usize) {
        self.highlighted.set(index);
    }

    /// Returns recently executed command IDs, most recent first.
    pub fn recent_ids(&self) -> Vec<String> {
        self.recent_ids.get()
    }

    /// Records `id` at the front of the recent commands list (deduplicated,
    /// capped at 8 entries).
    pub fn record_recent(&self, id: impl Into<String>) {
        let id = id.into();
        self.recent_ids.update(|list| {
            list.retain(|existing| existing != &id);
            list.insert(0, id);
            list.truncate(MAX_RECENT_ITEMS);
        });
    }
}

// =============================================================================
// Filtering & Grouping
// =============================================================================

struct MatchedCommand {
    item: CommandItem,
    score: i32,
    label_ranges: Vec<Range<usize>>,
    is_recent: bool,
    original_index: usize,
}

fn score_command(query: &str, item: &CommandItem) -> Option<(i32, Vec<Range<usize>>)> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Some((0, Vec::new()));
    }

    let mut best_score: Option<i32> = None;
    let mut best_label_ranges: Vec<Range<usize>> = Vec::new();

    if let Some(m) = fuzzy_match(trimmed, &item.label) {
        best_score = Some(m.score + 20);
        best_label_ranges = m.ranges;
    }

    if let Some(ref cat) = item.category {
        let combined = format!("{cat} {}", item.label);
        if let Some(m) = fuzzy_match(trimmed, &combined) {
            let candidate_score = m.score + 8;
            if best_score.is_none_or(|s| candidate_score > s) {
                best_score = Some(candidate_score);
                // Re-project any portion of the match that fell inside `label`.
                let prefix_len = cat.len() + 1;
                best_label_ranges = m
                    .ranges
                    .into_iter()
                    .filter_map(|r| {
                        if r.end <= prefix_len {
                            None
                        } else {
                            Some(r.start.saturating_sub(prefix_len)..(r.end - prefix_len))
                        }
                    })
                    .collect();
            }
        }
    }

    if let Some(ref sub) = item.subtitle
        && let Some(m) = fuzzy_match(trimmed, sub)
        && best_score.is_none_or(|s| m.score > s)
    {
        best_score = Some(m.score);
    }

    for kw in &item.keywords {
        if let Some(m) = fuzzy_match(trimmed, kw)
            && best_score.is_none_or(|s| m.score > s)
        {
            best_score = Some(m.score);
        }
    }

    best_score.map(|score| (score, best_label_ranges))
}

fn filter_commands(
    items: &[CommandItem],
    query: &str,
    show_recent: bool,
    recent_ids: &[String],
) -> Vec<MatchedCommand> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        let mut out: Vec<MatchedCommand> = Vec::with_capacity(items.len());
        if show_recent && !recent_ids.is_empty() {
            for recent_id in recent_ids {
                if let Some((idx, item)) = items
                    .iter()
                    .enumerate()
                    .find(|(_, it)| &it.id == recent_id && !it.disabled)
                {
                    out.push(MatchedCommand {
                        item: item.clone(),
                        score: 0,
                        label_ranges: Vec::new(),
                        is_recent: true,
                        original_index: idx,
                    });
                }
            }
        }
        for (idx, item) in items.iter().enumerate() {
            if show_recent && recent_ids.iter().any(|r| r == &item.id) && !item.disabled {
                continue;
            }
            out.push(MatchedCommand {
                item: item.clone(),
                score: 0,
                label_ranges: Vec::new(),
                is_recent: false,
                original_index: idx,
            });
        }
        return out;
    }

    let mut matched: Vec<MatchedCommand> = items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            let (score, label_ranges) = score_command(trimmed, item)?;
            Some(MatchedCommand {
                item: item.clone(),
                score,
                label_ranges,
                is_recent: false,
                original_index: idx,
            })
        })
        .collect();

    matched.sort_by(|a, b| {
        a.item
            .disabled
            .cmp(&b.item.disabled)
            .then_with(|| b.score.cmp(&a.score))
            .then_with(|| a.original_index.cmp(&b.original_index))
    });
    matched
}

fn find_next_enabled(items: &[MatchedCommand], current: usize, delta: isize) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let len = items.len();
    for step in 1..=len {
        let idx = if delta >= 0 {
            (current + step) % len
        } else {
            (current + len - (step % len)) % len
        };
        if !items[idx].item.disabled {
            return Some(idx);
        }
    }
    None
}

fn first_enabled(items: &[MatchedCommand]) -> Option<usize> {
    items.iter().position(|m| !m.item.disabled)
}

fn last_enabled(items: &[MatchedCommand]) -> Option<usize> {
    items.iter().rposition(|m| !m.item.disabled)
}

// =============================================================================
// Theme Snapshot
// =============================================================================

#[derive(Clone)]
struct CommandPaletteThemeData {
    background: Color,
    surface: Color,
    border: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    primary: Color,
    highlight_bg: Color,
    highlight_text: Color,
    hover_bg: Color,
    keycap_bg: Color,
    keycap_border: Color,
    body_font: TextMetrics,
    caption_font: TextMetrics,
    radius_sm: f32,
    radius_lg: f32,
    space_xs: f32,
    space_sm: f32,
    space_md: f32,
    space_lg: f32,
    density: f32,
    shadow: crate::theme::ShadowPreset,
}

impl CommandPaletteThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let radii = theme.radii();
        let spacing = theme.spacing();
        let density = theme.density().scale;
        let surface = colors.surface_elevated;
        let highlight_bg = colors.primary.with_alpha(0.16);
        let highlight_text = accessible_ink(colors.text, surface, 4.5);
        Self {
            background: colors.background,
            surface,
            border: colors.border,
            text: colors.text,
            text_secondary: colors.text_secondary,
            text_tertiary: colors.text_tertiary,
            primary: colors.primary,
            highlight_bg,
            highlight_text,
            hover_bg: colors.text.with_alpha(0.06),
            keycap_bg: colors.surface,
            keycap_border: colors.border,
            body_font: theme.text_style(TextTier::Body),
            caption_font: theme.text_style(TextTier::Caption),
            radius_sm: radii.sm,
            radius_lg: radii.lg,
            space_xs: spacing.xs,
            space_sm: spacing.sm,
            space_md: spacing.md,
            space_lg: spacing.lg,
            density,
            shadow: theme.shadow_preset(ShadowLevel::Xl),
        }
    }
}

// =============================================================================
// CommandPalette Builder
// =============================================================================

/// Builder for a searchable [`CommandPalette`] modal overlay.
///
/// Created via [`command_palette`].
pub struct CommandPalette {
    open: Signal<bool>,
    items: Rc<Vec<CommandItem>>,
    state: Option<CommandPaletteState>,
    key: Option<String>,
    placeholder: String,
    empty_message: String,
    width: f32,
    max_height: f32,
    show_recent: bool,
    theme_data: Option<CommandPaletteThemeData>,
    on_select: Option<Rc<dyn Fn(&str) + 'static>>,
    on_close: Option<Rc<dyn Fn() + 'static>>,
}

/// Creates a command palette modal overlay bound to `open` and populated with
/// `items`.
///
/// When `open` is `true`, the palette appears anchored near the top-center of
/// the viewport with an auto-focused search input, fuzzy-filtered grouped rows,
/// keyboard navigation (`↑`/`↓`/`Home`/`End`/`Enter`/`Esc`), and shortcut
/// badges.
pub fn command_palette(open: &Signal<bool>, items: Vec<CommandItem>) -> CommandPalette {
    CommandPalette {
        open: open.clone(),
        items: Rc::new(items),
        state: None,
        key: None,
        placeholder: "Type a command or search…".to_string(),
        empty_message: "No matching commands".to_string(),
        width: DEFAULT_PALETTE_WIDTH,
        max_height: DEFAULT_RESULTS_MAX_HEIGHT,
        show_recent: false,
        theme_data: None,
        on_select: None,
        on_close: None,
    }
}

impl CommandPalette {
    /// Uses an explicit [`CommandPaletteState`] instead of self-managed state.
    pub fn state(mut self, state: &CommandPaletteState) -> Self {
        self.state = Some(state.clone());
        self
    }

    /// Sets a stable key for the overlay and its uncontrolled state slot.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the search input placeholder text.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Sets the message shown when no commands match the current query.
    pub fn empty_message(mut self, text: impl Into<String>) -> Self {
        self.empty_message = text.into();
        self
    }

    /// Sets the preferred logical width of the palette card (default: `560.0`).
    ///
    /// Automatically clamps to the available viewport width with horizontal
    /// breathing room on narrow windows.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(240.0);
        self
    }

    /// Sets the maximum logical height of the scrollable results list
    /// (default: `360.0`).
    pub fn max_height(mut self, max_height: f32) -> Self {
        self.max_height = max_height.max(120.0);
        self
    }

    /// Shows a `"Recent"` section at the top when the query is empty
    /// (default: `false`).
    pub fn show_recent(mut self, show: bool) -> Self {
        self.show_recent = show;
        self
    }

    /// Overrides the theme used to style the palette.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(CommandPaletteThemeData::from_theme(theme));
        self
    }

    /// Registers a callback invoked with the chosen command's [`CommandItem::id`]
    /// after closing the palette.
    pub fn on_select<F: Fn(&str) + 'static>(mut self, handler: F) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Registers a callback invoked whenever the palette is dismissed without
    /// selecting a command (Escape or backdrop click).
    pub fn on_close<F: Fn() + 'static>(mut self, handler: F) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Builds the command palette modal overlay carrier [`View`].
    pub fn build(self) -> View {
        let base_key = uncontrolled_slot_key("command-palette", self.key.as_deref());
        let state = self
            .state
            .unwrap_or_else(|| crate::widgets::cached_uncontrolled_command_palette(&base_key));
        let open = self.open;
        let items = self.items;
        let placeholder = self.placeholder;
        let empty_message = self.empty_message;
        let width = self.width;
        let max_height = self.max_height;
        let show_recent = self.show_recent;
        let explicit_theme = self.theme_data;
        let on_select = self.on_select;
        let on_close = self.on_close;

        let dismiss_state = state.clone();
        let dismiss_cb = on_close.clone();
        let modal_key = format!("{base_key}-modal");
        let content_key = base_key.clone();

        Modal::new(&open)
            .key(modal_key)
            .backdrop(ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.35)))
            .dismiss_on_outside(true)
            .dismiss_on_escape(false)
            .trap_focus(true)
            .on_dismiss(move |_| {
                dismiss_state.reset();
                if let Some(ref cb) = dismiss_cb {
                    cb();
                }
            })
            .content(move || {
                build_palette_card(
                    &content_key,
                    &open,
                    &state,
                    &items,
                    &placeholder,
                    &empty_message,
                    width,
                    max_height,
                    show_recent,
                    explicit_theme.as_ref(),
                    on_select.as_ref(),
                    on_close.as_ref(),
                )
            })
            .build()
    }
}

impl From<CommandPalette> for View {
    fn from(palette: CommandPalette) -> Self {
        palette.build()
    }
}

#[allow(clippy::too_many_arguments)]
fn build_palette_card(
    base_key: &str,
    open: &Signal<bool>,
    state: &CommandPaletteState,
    items: &Rc<Vec<CommandItem>>,
    placeholder: &str,
    empty_message: &str,
    preferred_width: f32,
    max_height: f32,
    show_recent: bool,
    explicit_theme: Option<&CommandPaletteThemeData>,
    on_select: Option<&Rc<dyn Fn(&str) + 'static>>,
    on_close: Option<&Rc<dyn Fn() + 'static>>,
) -> View {
    let tc = explicit_theme
        .cloned()
        .unwrap_or_else(|| CommandPaletteThemeData::from_theme(&*ThemeContext::current_theme()));

    let query_text = state.query.get();
    let recent_ids = if show_recent {
        state.recent_ids.get()
    } else {
        Vec::new()
    };
    let filtered = Rc::new(filter_commands(
        items,
        &query_text,
        show_recent,
        &recent_ids,
    ));

    // Keep highlight pointed at a valid, non-disabled index whenever filtering shrinks the list.
    let raw_hi = state.highlighted.get();
    let active_idx = if raw_hi < filtered.len() && !filtered[raw_hi].item.disabled {
        Some(raw_hi)
    } else {
        first_enabled(&filtered)
    };

    let vp = crate::viewport().get();
    let card_width = preferred_width.min((vp.width - 32.0).max(240.0));
    let list_max_h = max_height.min((vp.height - 200.0).max(120.0));

    // Helper closure to execute a command by filtered index.
    let run_item: Rc<dyn Fn(usize)> = {
        let open = open.clone();
        let state = state.clone();
        let filtered = Rc::clone(&filtered);
        let on_select = on_select.cloned();
        Rc::new(move |idx: usize| {
            let Some(matched) = filtered.get(idx) else {
                return;
            };
            if matched.item.disabled {
                return;
            }
            let id = matched.item.id.clone();
            state.record_recent(id.clone());
            state.reset();
            open.set(false);
            if let Some(ref cb) = on_select {
                cb(&id);
            }
        })
    };

    // Build search bar row.
    let search_icon = icon(WidgetIcons::pick_or(|i| i.search, '?'))
        .size(16.0 * tc.density)
        .color(tc.text_tertiary)
        .build()
        .with_style(|s| s.flex_shrink(0.0).pointer_events(false));

    let query_state_for_change = state.clone();
    let submit_state = state.clone();
    let submit_filtered = Rc::clone(&filtered);
    let run_for_submit = Rc::clone(&run_item);
    let search_input = text_input(&state.query)
        .key(format!("{base_key}-input"))
        .placeholder(placeholder)
        .consume_vertical_arrows(false)
        .clearable(true)
        .request_focus()
        .on_change(move |_| {
            query_state_for_change.highlighted.set(0);
            query_state_for_change
                .scroll
                .update(|s| s.scroll_to(0.0, false));
        })
        .on_submit(move |_| {
            let idx = submit_state.highlighted.get_untracked();
            let target = if idx < submit_filtered.len() && !submit_filtered[idx].item.disabled {
                Some(idx)
            } else {
                first_enabled(&submit_filtered)
            };
            if let Some(i) = target {
                run_for_submit(i);
            }
        })
        .build()
        .with_style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0));

    let esc_badge = keycap_badge("Esc", &tc);

    let search_row = View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(Space::Px(tc.space_sm))
                .padding_vh(Space::Px(tc.space_sm), Space::Px(tc.space_md))
                .flex_shrink(0.0),
        )
        .children(vec![search_icon, search_input, esc_badge]);

    // Build results list (grouped by category when query is empty, or ranked list
    // when filtering; keeps group headers for visual clarity on empty query).
    let show_headers = query_text.trim().is_empty();
    let mut list_children: Vec<View> = Vec::new();
    let mut last_group: Option<String> = None;
    let mut row_offsets: Vec<f32> = Vec::with_capacity(filtered.len());
    let mut cursor_y: f32 = tc.space_xs;

    if filtered.is_empty() {
        list_children.push(
            View::new()
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .padding_vh(Space::Px(tc.space_lg * 1.5), Space::Px(tc.space_lg))
                        .center(),
                )
                .child(
                    View::new()
                        .text(empty_message)
                        .typography(tc.body_font)
                        .text_color(tc.text_tertiary),
                ),
        );
    } else {
        for (idx, matched) in filtered.iter().enumerate() {
            if show_headers {
                let group_name = if matched.is_recent {
                    Some("Recent".to_string())
                } else {
                    matched.item.category.clone()
                };
                if group_name != last_group {
                    if let Some(ref heading) = group_name {
                        let top_pad = if list_children.is_empty() {
                            tc.space_xs
                        } else {
                            tc.space_sm
                        };
                        let mut heading_font = tc.caption_font;
                        heading_font.weight = FontWeight::SemiBold;
                        list_children.push(
                            View::new()
                                .style(
                                    Style::new()
                                        .width_percent(100.0)
                                        .padding_edges(
                                            Space::Px(top_pad),
                                            Space::Px(tc.space_md),
                                            Space::Px(tc.space_xs * 0.5),
                                            Space::Px(tc.space_md),
                                        )
                                        .flex_shrink(0.0),
                                )
                                .child(
                                    View::new()
                                        .text(heading.as_str())
                                        .typography(heading_font)
                                        .text_color(tc.text_tertiary)
                                        .truncate(),
                                ),
                        );
                        cursor_y += ESTIMATED_HEADER_HEIGHT;
                    }
                    last_group = group_name;
                }
            }

            row_offsets.push(cursor_y);
            cursor_y += ESTIMATED_ROW_HEIGHT;

            let is_highlighted = active_idx == Some(idx);
            let row = build_command_row(
                base_key,
                idx,
                matched,
                is_highlighted,
                !show_headers,
                &tc,
                &state.highlighted,
                Rc::clone(&run_item),
            );
            list_children.push(row);
        }
    }

    let results_content = View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .padding_vh(Space::Px(tc.space_xs), Space::Px(tc.space_xs))
                .gap(Space::Px(2.0)),
        )
        .role(Role::List)
        .label("Commands")
        .children(list_children);

    // Compute a bounded content height for the scroll viewport so the auto-sized
    // modal card expands to show its matched rows without overflowing `list_max_h`
    // and never crushes the bottom divider / keyboard-hint footer out of frame.
    let estimated_content_h = if filtered.is_empty() {
        64.0 * tc.density
    } else {
        let mut h = tc.space_xs * 2.0 + 4.0;
        let mut seen_group: Option<String> = None;
        for matched in filtered.iter() {
            if show_headers {
                let g = if matched.is_recent {
                    Some("Recent".to_string())
                } else {
                    matched.item.category.clone()
                };
                if g != seen_group {
                    if g.is_some() {
                        h += ESTIMATED_HEADER_HEIGHT * tc.density;
                    }
                    seen_group = g;
                }
            }
            let has_secondary = matched.item.subtitle.is_some()
                || (!show_headers && matched.item.category.is_some());
            let row_h = if has_secondary {
                (ESTIMATED_ROW_HEIGHT + 16.0) * tc.density
            } else {
                (ESTIMATED_ROW_HEIGHT + 4.0) * tc.density
            };
            h += row_h + 2.0;
        }
        h
    };
    let results_height = estimated_content_h.clamp(56.0, list_max_h);

    let results_scroll = View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height(results_height)
                .flex_shrink(0.0)
                .overflow(Overflow::Hidden),
        )
        .child(
            scroll_view(results_content)
                .scroll(&state.scroll)
                .key_prefix(format!("{base_key}-scroll"))
                .build(),
        );

    // Compact keyboard-hint footer bar.
    let footer = build_footer(&tc, filtered.len()).key(format!("{base_key}-footer"));

    // Keyboard navigation handler attached to the palette container so arrows,
    // Home/End, Enter, and two-step Escape work smoothly while the search input
    // holds focus.
    let nav_filtered = Rc::clone(&filtered);
    let nav_state = state.clone();
    let nav_open = open.clone();
    let nav_on_close = on_close.cloned();
    let nav_run = Rc::clone(&run_item);
    let nav_offsets = Rc::new(row_offsets);
    let nav_viewport_h = list_max_h;

    let card_inner = View::new()
        .style(
            Style::new()
                .column()
                .width(card_width)
                .overflow(Overflow::Hidden),
        )
        .role(Role::Dialog)
        .label("Command Palette")
        .children(vec![
            search_row,
            divider().build(),
            results_scroll,
            divider().build(),
            footer,
        ])
        .on_key_down(move |event: &KeyEvent| {
            let KeyEvent::Down { key, .. } = event else {
                return EventResult::Propagate;
            };
            match key {
                Key::Down => {
                    let current = nav_state.highlighted.get_untracked();
                    let next = if nav_filtered.is_empty() {
                        None
                    } else if current >= nav_filtered.len() {
                        first_enabled(&nav_filtered)
                    } else {
                        find_next_enabled(&nav_filtered, current, 1)
                    };
                    if let Some(idx) = next {
                        nav_state.highlighted.set(idx);
                        scroll_row_into_view(&nav_state.scroll, &nav_offsets, idx, nav_viewport_h);
                    }
                    EventResult::Consume
                }
                Key::Up => {
                    let current = nav_state.highlighted.get_untracked();
                    let prev = if nav_filtered.is_empty() {
                        None
                    } else if current >= nav_filtered.len() {
                        last_enabled(&nav_filtered)
                    } else {
                        find_next_enabled(&nav_filtered, current, -1)
                    };
                    if let Some(idx) = prev {
                        nav_state.highlighted.set(idx);
                        scroll_row_into_view(&nav_state.scroll, &nav_offsets, idx, nav_viewport_h);
                    }
                    EventResult::Consume
                }
                Key::Home => {
                    if let Some(idx) = first_enabled(&nav_filtered) {
                        nav_state.highlighted.set(idx);
                        nav_state.scroll.update(|s| s.scroll_to(0.0, false));
                    }
                    EventResult::Consume
                }
                Key::End => {
                    if let Some(idx) = last_enabled(&nav_filtered) {
                        nav_state.highlighted.set(idx);
                        scroll_row_into_view(&nav_state.scroll, &nav_offsets, idx, nav_viewport_h);
                    }
                    EventResult::Consume
                }
                Key::Enter => {
                    let idx = nav_state.highlighted.get_untracked();
                    let target = if idx < nav_filtered.len() && !nav_filtered[idx].item.disabled {
                        Some(idx)
                    } else {
                        first_enabled(&nav_filtered)
                    };
                    if let Some(i) = target {
                        nav_run(i);
                    }
                    EventResult::Consume
                }
                Key::Escape => {
                    // Two-step Escape: clear a non-empty filter query first,
                    // then dismiss the palette on the next Escape press.
                    if !nav_state.query.get().is_empty() {
                        nav_state.reset();
                    } else {
                        nav_state.reset();
                        nav_open.set(false);
                        if let Some(ref cb) = nav_on_close {
                            cb();
                        }
                    }
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            }
        });

    let card = panel()
        .flush()
        .build(vec![card_inner])
        .with_style(move |s| {
            let mut style = s
                .background(tc.surface)
                .border(1.0, tc.border)
                .corner_radius(Radius::Px(tc.radius_lg))
                .overflow(Overflow::Hidden);
            if tc.shadow.softness > 0.0 || tc.shadow.color.alpha() > 0.0 {
                style = style.shadow(tc.shadow.softness, tc.shadow.color, tc.shadow.offset);
            }
            style
        });

    // Anchor the palette near the top of the viewport (rather than dead-center
    // vertically) so the search input stays stationary as results filter.
    let top_inset = (vp.height * 0.12).clamp(24.0, 96.0);
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .align(AlignItems::Center)
                .padding_edges(
                    Space::Px(top_inset),
                    Space::Px(16.0),
                    Space::Px(24.0),
                    Space::Px(16.0),
                ),
        )
        .child(card)
}

#[allow(clippy::too_many_arguments)]
fn build_command_row(
    base_key: &str,
    idx: usize,
    matched: &MatchedCommand,
    is_highlighted: bool,
    show_category_prefix: bool,
    tc: &CommandPaletteThemeData,
    highlighted_sig: &Signal<usize>,
    run_item: Rc<dyn Fn(usize)>,
) -> View {
    let disabled = matched.item.disabled;
    let text_color = if disabled {
        tc.text_tertiary
    } else if is_highlighted {
        tc.highlight_text
    } else {
        tc.text
    };

    let mut row_children: Vec<View> = Vec::with_capacity(4);

    if let Some(ref src) = matched.item.icon {
        let ic = icon(*src)
            .size(15.0 * tc.density)
            .color(if disabled {
                tc.text_tertiary
            } else if is_highlighted {
                tc.primary
            } else {
                tc.text_secondary
            })
            .build()
            .with_style(|s| s.flex_shrink(0.0).pointer_events(false));
        row_children.push(ic);
    }

    let label_view = if !matched.label_ranges.is_empty() && !disabled {
        let accent = accessible_ink(tc.primary, tc.surface, 3.5);
        rich_label(highlighted_rich_text(
            &matched.item.label,
            &matched.label_ranges,
            accent,
        ))
        .tier(TextTier::Body)
        .color(text_color)
        .overflow(TextOverflow::Ellipsis)
        .build()
        .with_style(|s| s.pointer_events(false))
    } else {
        View::new()
            .text(&matched.item.label)
            .typography(tc.body_font)
            .text_color(text_color)
            .truncate()
            .style(Style::new().pointer_events(false))
    };

    let mut text_col_children = vec![label_view];

    // Show category pill or subtitle inline/below when helpful.
    let secondary_line = match (&matched.item.category, &matched.item.subtitle) {
        (Some(cat), Some(sub)) if show_category_prefix => Some(format!("{cat} · {sub}")),
        (Some(cat), None) if show_category_prefix => Some(cat.clone()),
        (_, Some(sub)) => Some(sub.clone()),
        _ => None,
    };
    if let Some(sub) = secondary_line {
        text_col_children.push(
            View::new()
                .text(sub)
                .typography(tc.caption_font)
                .text_color(tc.text_tertiary)
                .truncate()
                .style(Style::new().pointer_events(false)),
        );
    }

    let text_col = View::new()
        .style(
            Style::new()
                .column()
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(0.0)
                .gap(Space::Px(1.0))
                .pointer_events(false),
        )
        .children(text_col_children);
    row_children.push(text_col);

    if let Some(ref sc) = matched.item.shortcut {
        row_children.push(keycap_badge(sc, tc));
    }

    let row_bg = if is_highlighted && !disabled {
        tc.highlight_bg
    } else {
        Color::TRANSPARENT
    };

    let mut row = View::new()
        .key(format!("{base_key}-row-{}", matched.item.id))
        .style(
            Style::new()
                .row()
                .width_percent(100.0)
                .align(AlignItems::Center)
                .gap(Space::Px(tc.space_sm))
                .padding_vh(Space::Px(tc.space_xs * 1.5), Space::Px(tc.space_sm))
                .min_height(34.0 * tc.density)
                .background(row_bg)
                .corner_radius(Radius::Px(tc.radius_sm))
                .cursor(if disabled {
                    CursorStyle::Default
                } else {
                    CursorStyle::Pointer
                })
                .flex_shrink(0.0),
        )
        .role(Role::ListItem)
        .label(&matched.item.label)
        .a11y_selected(is_highlighted && !disabled)
        .children(row_children);

    if !disabled {
        if !is_highlighted {
            row = row.hover_style(StyleOverride::new().background(tc.hover_bg));
        }
        let hi_sig = highlighted_sig.clone();
        row = row
            .on_mouse_enter(move |_| {
                if hi_sig.get_untracked() != idx {
                    hi_sig.set(idx);
                }
                EventResult::Propagate
            })
            .on_click(move || {
                run_item(idx);
            });
    }

    row
}

fn keycap_badge(text: &str, tc: &CommandPaletteThemeData) -> View {
    View::new()
        .style(
            Style::new()
                .padding_vh(Space::Px(2.0), Space::Px(tc.space_xs * 1.5))
                .background(tc.keycap_bg)
                .border(1.0, tc.keycap_border)
                .corner_radius(Radius::Px(tc.radius_sm))
                .flex_shrink(0.0)
                .pointer_events(false),
        )
        .child(
            View::new()
                .text(text)
                .typography(tc.caption_font)
                .text_color(tc.text_secondary)
                .truncate(),
        )
}

fn build_footer(tc: &CommandPaletteThemeData, count: usize) -> View {
    let mut key_font = tc.caption_font;
    key_font.weight = FontWeight::Medium;
    let hint = |keys: &str, desc: &str| {
        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(Space::Px(4.0))
                    .flex_shrink(0.0),
            )
            .children(vec![
                View::new()
                    .text(keys)
                    .typography(key_font)
                    .text_color(tc.text_secondary),
                View::new()
                    .text(desc)
                    .typography(tc.caption_font)
                    .text_color(tc.text_tertiary),
            ])
    };

    let count_label = if count == 1 {
        "1 command".to_string()
    } else {
        format!("{count} commands")
    };

    View::new()
        .style(
            Style::new()
                .row()
                .width_percent(100.0)
                .min_height(28.0 * tc.density)
                .align(AlignItems::Center)
                .justify(JustifyContent::SpaceBetween)
                .padding_vh(Space::Px(tc.space_xs * 1.5), Space::Px(tc.space_md))
                .background(tc.background.with_alpha(0.5))
                .flex_shrink(0.0),
        )
        .children(vec![
            View::new()
                .style(
                    Style::new()
                        .row()
                        .align(AlignItems::Center)
                        .gap(Space::Px(tc.space_md)),
                )
                .children(vec![
                    hint("↑↓", "Navigate"),
                    hint("↵", "Run"),
                    hint("Esc", "Close"),
                ]),
            View::new()
                .text(count_label)
                .typography(tc.caption_font)
                .text_color(tc.text_tertiary),
        ])
}

fn scroll_row_into_view(
    scroll: &Signal<ScrollState>,
    offsets: &[f32],
    idx: usize,
    viewport_h: f32,
) {
    let Some(&row_y) = offsets.get(idx) else {
        return;
    };
    let current = scroll.get_untracked().offset();
    let row_bottom = row_y + ESTIMATED_ROW_HEIGHT;
    if row_y < current {
        scroll.update(|s| s.scroll_to(row_y, false));
    } else if row_bottom > current + viewport_h {
        let target = (row_bottom - viewport_h).max(0.0);
        scroll.update(|s| s.scroll_to(target, false));
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{InteractionContext, Modifiers, ViewTree};

    #[test]
    fn fuzzy_match_scores_exact_and_prefix_above_scattered() {
        let exact = fuzzy_match("save", "Save").expect("exact match");
        let prefix = fuzzy_match("save", "Save Project").expect("prefix match");
        let boundary = fuzzy_match("sp", "Save Project").expect("word boundary match");
        let scattered = fuzzy_match("sp", "Show Inspector Panel").expect("scattered match");

        assert!(exact.score > prefix.score);
        assert!(prefix.score > boundary.score);
        assert!(boundary.score >= scattered.score);
        assert!(fuzzy_match("xyz", "Save Project").is_none());
    }

    #[test]
    fn fuzzy_match_unicode_ranges_are_valid_utf8_slices() {
        let text = "Über Export — Café";
        let m = fuzzy_match("uec", "Über Export — Café");
        assert!(m.is_none());
        let m2 = fuzzy_match("üec", text).expect("unicode match");
        for r in &m2.ranges {
            assert!(text.get(r.clone()).is_some(), "invalid UTF-8 range {r:?}");
        }
    }

    #[test]
    fn filter_commands_matches_keywords_and_recent_pinning() {
        let items = vec![
            CommandItem::new("a", "Export Project").category("File"),
            CommandItem::new("b", "Toggle Appearance")
                .category("View")
                .keywords(["dark", "light"]),
            CommandItem::new("c", "Disabled Action").disabled(true),
        ];

        let dark_hits = filter_commands(&items, "dark", false, &[]);
        assert_eq!(dark_hits.len(), 1);
        assert_eq!(dark_hits[0].item.id, "b");

        let with_recent = filter_commands(&items, "", true, &["b".to_string()]);
        assert_eq!(with_recent[0].item.id, "b");
        assert!(with_recent[0].is_recent);
        assert_eq!(with_recent.len(), 3);
    }

    #[test]
    fn palette_keyboard_navigation_skips_disabled_and_executes_on_enter() {
        let open = Signal::new(true);
        let state = CommandPaletteState::new();
        let selected: Rc<std::cell::RefCell<Option<String>>> =
            Rc::new(std::cell::RefCell::new(None));
        let sel_cb = Rc::clone(&selected);

        let items = vec![
            CommandItem::new("first", "First Command"),
            CommandItem::new("skip", "Disabled Command").disabled(true),
            CommandItem::new("third", "Third Command"),
        ];

        let card = build_palette_card(
            "test-palette",
            &open,
            &state,
            &Rc::new(items),
            "Search…",
            "No results",
            560.0,
            360.0,
            false,
            None,
            Some(
                &(Rc::new(move |id: &str| {
                    *sel_cb.borrow_mut() = Some(id.to_string());
                }) as Rc<dyn Fn(&str)>),
            ),
            None,
        );

        let mut tree = ViewTree::new(card).expect("palette tree");
        tree.compute_layout(1024.0, 768.0).expect("palette layout");
        let mut ctx = InteractionContext::new();

        // Focus the search input inside the palette so key events bubble to the card.
        assert!(tree.find_view_by_key("test-palette-input").is_some());
        ctx.set_focused(Some("test-palette-input"));

        // Down from index 0 should skip disabled index 1 and land on index 2.
        let res = tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, Modifiers::none()));
        assert!(res);
        assert_eq!(state.highlighted(), 2);

        // Enter runs index 2 ("third"), closes palette, and records recent.
        let res_enter =
            tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::none()));
        assert!(res_enter);
        assert_eq!(selected.borrow().as_deref(), Some("third"));
        assert!(!open.get());
        assert_eq!(state.recent_ids(), vec!["third".to_string()]);
    }

    #[test]
    fn palette_escape_clears_query_first_then_closes() {
        let open = Signal::new(true);
        let state = CommandPaletteState::new();
        state.query().set("exp");
        let items = vec![CommandItem::new("exp", "Export")];

        let card = build_palette_card(
            "esc-palette",
            &open,
            &state,
            &Rc::new(items),
            "Search…",
            "No results",
            560.0,
            360.0,
            false,
            None,
            None,
            None,
        );

        let mut tree = ViewTree::new(card).expect("palette tree");
        tree.compute_layout(1024.0, 768.0).expect("palette layout");
        let mut ctx = InteractionContext::new();
        assert!(tree.find_view_by_key("esc-palette-input").is_some());
        ctx.set_focused(Some("esc-palette-input"));

        // First Escape clears the query while keeping the palette open.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Escape, Modifiers::none()));
        assert!(open.get());
        assert_eq!(state.query().get(), "");

        // Second Escape closes the palette.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Escape, Modifiers::none()));
        assert!(!open.get());
    }

    #[test]
    fn palette_headless_layout_has_non_collapsed_bounds() {
        let open = Signal::new(true);
        let state = CommandPaletteState::new();
        let items = vec![
            CommandItem::new("a", "Export Project")
                .category("File")
                .shortcut("⌘E"),
            CommandItem::new("b", "Open Preferences")
                .category("File")
                .shortcut("⌘,"),
            CommandItem::new("c", "Toggle Dark Mode").category("View"),
        ];

        let card = build_palette_card(
            "layout-palette",
            &open,
            &state,
            &Rc::new(items),
            "Search…",
            "No results",
            560.0,
            360.0,
            false,
            None,
            None,
            None,
        );

        let mut tree = ViewTree::new(card).expect("palette tree");
        tree.compute_layout(1280.0, 800.0).expect("layout");

        let input_id = tree
            .find_view_by_key("layout-palette-input")
            .expect("input");
        let row_a = tree
            .find_view_by_key("layout-palette-row-a")
            .expect("row a");
        let row_b = tree
            .find_view_by_key("layout-palette-row-b")
            .expect("row b");

        let input_b = tree.get_bounds(input_id).expect("input bounds");
        let a_b = tree.get_bounds(row_a).expect("row a bounds");
        let b_b = tree.get_bounds(row_b).expect("row b bounds");

        let footer_id = tree
            .find_view_by_key("layout-palette-footer")
            .expect("footer");
        let footer_b = tree.get_bounds(footer_id).expect("footer bounds");

        assert!(input_b.height >= 24.0, "input collapsed: {input_b:?}");
        assert!(a_b.height >= 28.0, "row a collapsed: {a_b:?}");
        assert!(
            a_b.y >= input_b.y + input_b.height,
            "row a overlaps input: {a_b:?} vs {input_b:?}"
        );
        assert!(
            b_b.y >= a_b.y + a_b.height,
            "row b overlaps row a: {b_b:?} vs {a_b:?}"
        );
        assert!(
            footer_b.height >= 20.0 && footer_b.y >= b_b.y + b_b.height - 1.0,
            "footer must remain visible below results: footer={footer_b:?}, row_b={b_b:?}"
        );

        // Label match ranges must stay highlighted even when an exact keyword outscores the label.
        let kw_item = CommandItem::new("insert:Alert", "Insert Alert").keywords(["Alert"]);
        let (_, ranges) = score_command("alert", &kw_item).expect("should match");
        assert!(
            !ranges.is_empty(),
            "matched characters in label must stay highlighted when a keyword also matches"
        );
    }
}

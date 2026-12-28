//! Built-in SVG icons for widget chrome and standard UI actions.
//!
//! Provides SVG icon sources for standard widget elements like chevrons,
//! close buttons, and checkmarks, as well as commonly needed application
//! icons (search, clipboard, navigation, etc.). Each icon rasterizes on
//! demand at the size it is laid out at, so it is crisp at any display
//! size and DPI — there is no startup bake.
//!
//! # Usage
//!
//! ```ignore
//! // No loading step: the built-in set is available anywhere.
//! let icons = WidgetIcons::builtin();
//!
//! // Use in widgets — color is applied at render time:
//! let close_view = icon(icons.close)
//!     .size(16.0)
//!     .color(Color::WHITE)
//!     .build();
//! ```
//!
//! # Tinting
//!
//! Icons rasterize in white and are tinted at render time via Lumina's
//! template rendering mode. The rasterized alpha acts as a stencil for the
//! fill color set on the view. This means a single icon set works with any
//! theme — color is applied dynamically via `icon().color()`.
//!
//! # Icon Categories
//!
//! | Category | Icons |
//! |----------|-------|
//! | **Widget chrome** | checkmark, chevrons, close, disclosure, sort |
//! | **Actions** | search, plus, minus, copy, cut, paste, trash, undo, redo, refresh, save |
//! | **Navigation** | arrows, home, back/forward via arrows, fullscreen, zoom |
//! | **Status** | info, warning, error |
//! | **View** | grid\_view, list\_view, sidebar, eye, eye\_off, filter, palette |
//! | **File** | document, document\_new, folder, folder\_open, save, download, upload |
//! | **Media** | play, pause, stop, skip\_forward, skip\_back |
//! | **Text formatting** | bold, italic, underline, align\_left/center/right |
//! | **Misc** | settings, star, link, external\_link, lock, unlock, user, pin, etc. |

use crate::widgets::IconSource;

// =============================================================================
// SVG Data (embedded at compile time)
// =============================================================================

// -- Widget chrome --

/// Chevron pointing down — used for select dropdowns, collapsible sections.
pub const CHEVRON_DOWN_SVG: &[u8] = include_bytes!("chevron_down.svg");

/// Chevron pointing up — used for number input increment stepper.
pub const CHEVRON_UP_SVG: &[u8] = include_bytes!("chevron_up.svg");

/// Chevron pointing right — used for tree view collapsed nodes.
pub const CHEVRON_RIGHT_SVG: &[u8] = include_bytes!("chevron_right.svg");

/// Chevron pointing left.
pub const CHEVRON_LEFT_SVG: &[u8] = include_bytes!("chevron_left.svg");

/// Close/dismiss X — used for toast dismiss, dialog close, tag removal.
pub const CLOSE_SVG: &[u8] = include_bytes!("close.svg");

/// Checkmark — used for menu checked items, checkbox indicator.
pub const CHECKMARK_SVG: &[u8] = include_bytes!("checkmark.svg");

/// Disclosure triangle pointing right — smaller chevron for tree items and submenus.
pub const DISCLOSURE_RIGHT_SVG: &[u8] = include_bytes!("disclosure_right.svg");

/// Disclosure triangle pointing down — for expanded tree items.
pub const DISCLOSURE_DOWN_SVG: &[u8] = include_bytes!("disclosure_down.svg");

/// Sort ascending arrow — compact upward chevron for table column headers.
pub const SORT_ASC_SVG: &[u8] = include_bytes!("sort_asc.svg");

/// Sort descending arrow — compact downward chevron for table column headers.
pub const SORT_DESC_SVG: &[u8] = include_bytes!("sort_desc.svg");

// -- Actions --

/// Magnifying glass — search/find.
pub const SEARCH_SVG: &[u8] = include_bytes!("search.svg");

/// Plus sign — add item.
pub const PLUS_SVG: &[u8] = include_bytes!("plus.svg");

/// Minus sign — remove item.
pub const MINUS_SVG: &[u8] = include_bytes!("minus.svg");

/// Undo — counter-clockwise arrow.
pub const UNDO_SVG: &[u8] = include_bytes!("undo.svg");

/// Redo — clockwise arrow.
pub const REDO_SVG: &[u8] = include_bytes!("redo.svg");

/// Copy — overlapping rectangles.
pub const COPY_SVG: &[u8] = include_bytes!("copy.svg");

/// Cut — scissors.
pub const CUT_SVG: &[u8] = include_bytes!("cut.svg");

/// Paste — clipboard.
pub const PASTE_SVG: &[u8] = include_bytes!("paste.svg");

/// Trash — delete/remove.
pub const TRASH_SVG: &[u8] = include_bytes!("trash.svg");

/// Refresh — circular arrows for reload/retry.
pub const REFRESH_SVG: &[u8] = include_bytes!("refresh.svg");

/// Settings — gear/cog.
pub const SETTINGS_SVG: &[u8] = include_bytes!("settings.svg");

// -- Navigation --

/// Arrow pointing left — navigation/toolbar arrow.
pub const ARROW_LEFT_SVG: &[u8] = include_bytes!("arrow_left.svg");

/// Arrow pointing right — navigation/toolbar arrow.
pub const ARROW_RIGHT_SVG: &[u8] = include_bytes!("arrow_right.svg");

/// Arrow pointing up — navigation/toolbar arrow.
pub const ARROW_UP_SVG: &[u8] = include_bytes!("arrow_up.svg");

/// Arrow pointing down — navigation/toolbar arrow.
pub const ARROW_DOWN_SVG: &[u8] = include_bytes!("arrow_down.svg");

/// Home — house icon for start/dashboard.
pub const HOME_SVG: &[u8] = include_bytes!("home.svg");

/// Fullscreen — expand to fill screen.
pub const FULLSCREEN_SVG: &[u8] = include_bytes!("fullscreen.svg");

/// Exit fullscreen — shrink from fullscreen.
pub const FULLSCREEN_EXIT_SVG: &[u8] = include_bytes!("fullscreen_exit.svg");

/// Zoom in — magnifying glass with plus.
pub const ZOOM_IN_SVG: &[u8] = include_bytes!("zoom_in.svg");

/// Zoom out — magnifying glass with minus.
pub const ZOOM_OUT_SVG: &[u8] = include_bytes!("zoom_out.svg");

// -- Status --

/// Info — circle with "i".
pub const INFO_SVG: &[u8] = include_bytes!("info.svg");

/// Warning — triangle with "!".
pub const WARNING_SVG: &[u8] = include_bytes!("warning.svg");

/// Error — circle with X.
pub const ERROR_SVG: &[u8] = include_bytes!("error.svg");

// -- View --

/// Eye — visibility on.
pub const EYE_SVG: &[u8] = include_bytes!("eye.svg");
/// Palette: an artist's palette with three paint wells — a theme or colour
/// chooser.
pub const PALETTE_SVG: &[u8] = include_bytes!("palette.svg");

/// Eye with slash — visibility off.
pub const EYE_OFF_SVG: &[u8] = include_bytes!("eye_off.svg");

/// Three horizontal dots — overflow/more actions menu.
pub const MORE_HORIZONTAL_SVG: &[u8] = include_bytes!("more_horizontal.svg");

/// Three horizontal lines — hamburger menu.
pub const MENU_SVG: &[u8] = include_bytes!("menu.svg");

/// 2x2 grid — grid view mode.
pub const GRID_VIEW_SVG: &[u8] = include_bytes!("grid_view.svg");

/// Lines with bullets — list view mode.
pub const LIST_VIEW_SVG: &[u8] = include_bytes!("list_view.svg");

/// Rectangle with left partition — sidebar panel.
pub const SIDEBAR_SVG: &[u8] = include_bytes!("sidebar.svg");

/// Funnel — filter/narrow results.
pub const FILTER_SVG: &[u8] = include_bytes!("filter.svg");

// -- File --

/// Page — generic document/file.
pub const DOCUMENT_SVG: &[u8] = include_bytes!("document.svg");

/// Page with plus — new document.
pub const DOCUMENT_NEW_SVG: &[u8] = include_bytes!("document_new.svg");

/// Closed folder — directory/container.
pub const FOLDER_SVG: &[u8] = include_bytes!("folder.svg");

/// Open folder — expanded directory.
pub const FOLDER_OPEN_SVG: &[u8] = include_bytes!("folder_open.svg");

/// Floppy disk — save.
pub const SAVE_SVG: &[u8] = include_bytes!("save.svg");

/// Arrow into tray — download.
pub const DOWNLOAD_SVG: &[u8] = include_bytes!("download.svg");

/// Arrow from tray — upload.
pub const UPLOAD_SVG: &[u8] = include_bytes!("upload.svg");

// -- Media --

/// Triangle — play.
pub const PLAY_SVG: &[u8] = include_bytes!("play.svg");

/// Two vertical bars — pause.
pub const PAUSE_SVG: &[u8] = include_bytes!("pause.svg");

/// Square — stop.
pub const STOP_SVG: &[u8] = include_bytes!("stop.svg");

/// Triangle with bar — skip forward.
pub const SKIP_FORWARD_SVG: &[u8] = include_bytes!("skip_forward.svg");

/// Triangle with bar — skip back.
pub const SKIP_BACK_SVG: &[u8] = include_bytes!("skip_back.svg");

// -- Text formatting --

/// Bold B.
pub const BOLD_SVG: &[u8] = include_bytes!("bold.svg");

/// Italic I.
pub const ITALIC_SVG: &[u8] = include_bytes!("italic.svg");

/// Underlined U.
pub const UNDERLINE_SVG: &[u8] = include_bytes!("underline.svg");

/// Lines flush left — left text alignment.
pub const ALIGN_LEFT_SVG: &[u8] = include_bytes!("align_left.svg");

/// Lines centered — center text alignment.
pub const ALIGN_CENTER_SVG: &[u8] = include_bytes!("align_center.svg");

/// Lines flush right — right text alignment.
pub const ALIGN_RIGHT_SVG: &[u8] = include_bytes!("align_right.svg");

// -- Misc --

/// Five-pointed star outline — favorite/bookmark.
pub const STAR_SVG: &[u8] = include_bytes!("star.svg");

/// Five-pointed star filled — active favorite.
pub const STAR_FILLED_SVG: &[u8] = include_bytes!("star_filled.svg");

/// Chain links — hyperlink.
pub const LINK_SVG: &[u8] = include_bytes!("link.svg");

/// Box with arrow — opens in new window/external.
pub const EXTERNAL_LINK_SVG: &[u8] = include_bytes!("external_link.svg");

/// Six-dot grip — drag to reorder.
pub const DRAG_HANDLE_SVG: &[u8] = include_bytes!("drag_handle.svg");

/// Person silhouette — user/account.
pub const USER_SVG: &[u8] = include_bytes!("user.svg");

/// Closed padlock — locked/secure.
pub const LOCK_SVG: &[u8] = include_bytes!("lock.svg");

/// Open padlock — unlocked.
pub const UNLOCK_SVG: &[u8] = include_bytes!("unlock.svg");

/// Calendar page — date picker.
pub const CALENDAR_SVG: &[u8] = include_bytes!("calendar.svg");

/// Clock face — time picker.
pub const CLOCK_SVG: &[u8] = include_bytes!("clock.svg");

/// Push pin — keep visible/pinned.
pub const PIN_SVG: &[u8] = include_bytes!("pin.svg");

// =============================================================================
// Widget Icons
// =============================================================================

/// The standard widget and application icon set.
///
/// Every field is an [`IconSource`] ready to pass to
/// [`icon()`](crate::widgets::icon()). The built-in set
/// ([`WidgetIcons::builtin()`]) carries SVG sources that rasterize on
/// demand at each icon's laid-out size, so icons stay crisp at any size.
///
/// # Tinting
///
/// Icons rasterize in white and are tinted at render time via template
/// rendering. Set the desired color with `icon(source).color(my_color)`.
/// A single icon set works across all themes.
///
/// # Categories
///
/// Icons are organized into logical groups. See the [module docs](self) for
/// the full list.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct WidgetIcons {
    // -- Widget chrome --
    /// Chevron pointing down (select triggers, collapsible headers).
    pub chevron_down: IconSource,
    /// Chevron pointing up (number input increment stepper).
    pub chevron_up: IconSource,
    /// Chevron pointing right (collapsed tree nodes).
    pub chevron_right: IconSource,
    /// Chevron pointing left (stepping back through a sequence).
    pub chevron_left: IconSource,
    /// Close X (toast dismiss, dialog close).
    pub close: IconSource,
    /// Checkmark (menu checked state).
    pub checkmark: IconSource,
    /// Small disclosure arrow pointing right (submenus, collapsed items).
    pub disclosure_right: IconSource,
    /// Small disclosure arrow pointing down (expanded items).
    pub disclosure_down: IconSource,
    /// Sort ascending arrow (table column headers).
    pub sort_asc: IconSource,
    /// Sort descending arrow (table column headers).
    pub sort_desc: IconSource,

    // -- Actions --
    /// Magnifying glass (search/find).
    pub search: IconSource,
    /// Plus sign (add item).
    pub plus: IconSource,
    /// Minus sign (remove item).
    pub minus: IconSource,
    /// Counter-clockwise arrow (undo).
    pub undo: IconSource,
    /// Clockwise arrow (redo).
    pub redo: IconSource,
    /// Overlapping rectangles (copy).
    pub copy: IconSource,
    /// Scissors (cut).
    pub cut: IconSource,
    /// Clipboard (paste).
    pub paste: IconSource,
    /// Trash can (delete).
    pub trash: IconSource,
    /// Circular arrows (refresh/reload).
    pub refresh: IconSource,
    /// Gear/cog (settings/preferences).
    pub settings: IconSource,

    // -- Navigation --
    /// Arrow pointing left.
    pub arrow_left: IconSource,
    /// Arrow pointing right.
    pub arrow_right: IconSource,
    /// Arrow pointing up.
    pub arrow_up: IconSource,
    /// Arrow pointing down.
    pub arrow_down: IconSource,
    /// House (home/start).
    pub home: IconSource,
    /// Expand corners (enter fullscreen).
    pub fullscreen: IconSource,
    /// Contract corners (exit fullscreen).
    pub fullscreen_exit: IconSource,
    /// Magnifying glass with plus (zoom in).
    pub zoom_in: IconSource,
    /// Magnifying glass with minus (zoom out).
    pub zoom_out: IconSource,

    // -- Status --
    /// Circle with "i" (information).
    pub info: IconSource,
    /// Triangle with "!" (warning).
    pub warning: IconSource,
    /// Circle with X (error).
    pub error: IconSource,

    // -- View --
    /// Eye open (visibility on).
    pub eye: IconSource,
    /// Palette: a theme or colour chooser.
    pub palette: IconSource,
    /// Eye with slash (visibility off).
    pub eye_off: IconSource,
    /// Three horizontal dots (overflow menu).
    pub more_horizontal: IconSource,
    /// Three horizontal lines (hamburger menu).
    pub menu: IconSource,
    /// 2x2 grid of squares (grid view).
    pub grid_view: IconSource,
    /// Lines with bullets (list view).
    pub list_view: IconSource,
    /// Rectangle with left partition (sidebar panel).
    pub sidebar: IconSource,
    /// Funnel (filter).
    pub filter: IconSource,

    // -- File --
    /// Page (generic document/file).
    pub document: IconSource,
    /// Page with plus (new document).
    pub document_new: IconSource,
    /// Closed folder (directory/container).
    pub folder: IconSource,
    /// Open folder (expanded directory).
    pub folder_open: IconSource,
    /// Floppy disk (save).
    pub save: IconSource,
    /// Arrow into tray (download).
    pub download: IconSource,
    /// Arrow from tray (upload).
    pub upload: IconSource,

    // -- Media --
    /// Play triangle.
    pub play: IconSource,
    /// Two vertical bars (pause).
    pub pause: IconSource,
    /// Square (stop).
    pub stop: IconSource,
    /// Triangle with bar (skip forward).
    pub skip_forward: IconSource,
    /// Triangle with bar (skip back).
    pub skip_back: IconSource,

    // -- Text formatting --
    /// Bold B.
    pub bold: IconSource,
    /// Italic I.
    pub italic: IconSource,
    /// Underlined U.
    pub underline: IconSource,
    /// Lines flush left (left alignment).
    pub align_left: IconSource,
    /// Lines centered (center alignment).
    pub align_center: IconSource,
    /// Lines flush right (right alignment).
    pub align_right: IconSource,

    // -- Misc --
    /// Five-pointed star outline (favorite).
    pub star: IconSource,
    /// Five-pointed star filled (active favorite).
    pub star_filled: IconSource,
    /// Chain links (hyperlink).
    pub link: IconSource,
    /// Box with arrow (external link).
    pub external_link: IconSource,
    /// Six-dot grip (drag handle).
    pub drag_handle: IconSource,
    /// Person silhouette (user/account).
    pub user: IconSource,
    /// Closed padlock (locked).
    pub lock: IconSource,
    /// Open padlock (unlocked).
    pub unlock: IconSource,
    /// Calendar page (date picker).
    pub calendar: IconSource,
    /// Clock face (time picker).
    pub clock: IconSource,
    /// Push pin (pinned).
    pub pin: IconSource,
}

impl WidgetIcons {
    /// The built-in icon set, backed by the embedded SVG sources.
    ///
    /// Each icon rasterizes on demand at the size it is laid out at (scaled
    /// by DPI) and is cached by content and size, so it is crisp at every
    /// display size — there is no fixed bake to upscale. Rasterization
    /// requires the `svg` feature; without it these sources render nothing,
    /// which is why [`current()`](Self::current) only serves this set on
    /// `svg` builds.
    #[cfg(feature = "svg")]
    pub const fn builtin() -> Self {
        Self {
            chevron_down: IconSource::Svg(CHEVRON_DOWN_SVG),
            chevron_up: IconSource::Svg(CHEVRON_UP_SVG),
            chevron_right: IconSource::Svg(CHEVRON_RIGHT_SVG),
            chevron_left: IconSource::Svg(CHEVRON_LEFT_SVG),
            close: IconSource::Svg(CLOSE_SVG),
            checkmark: IconSource::Svg(CHECKMARK_SVG),
            disclosure_right: IconSource::Svg(DISCLOSURE_RIGHT_SVG),
            disclosure_down: IconSource::Svg(DISCLOSURE_DOWN_SVG),
            sort_asc: IconSource::Svg(SORT_ASC_SVG),
            sort_desc: IconSource::Svg(SORT_DESC_SVG),
            search: IconSource::Svg(SEARCH_SVG),
            plus: IconSource::Svg(PLUS_SVG),
            minus: IconSource::Svg(MINUS_SVG),
            undo: IconSource::Svg(UNDO_SVG),
            redo: IconSource::Svg(REDO_SVG),
            copy: IconSource::Svg(COPY_SVG),
            cut: IconSource::Svg(CUT_SVG),
            paste: IconSource::Svg(PASTE_SVG),
            trash: IconSource::Svg(TRASH_SVG),
            refresh: IconSource::Svg(REFRESH_SVG),
            settings: IconSource::Svg(SETTINGS_SVG),
            arrow_left: IconSource::Svg(ARROW_LEFT_SVG),
            arrow_right: IconSource::Svg(ARROW_RIGHT_SVG),
            arrow_up: IconSource::Svg(ARROW_UP_SVG),
            arrow_down: IconSource::Svg(ARROW_DOWN_SVG),
            home: IconSource::Svg(HOME_SVG),
            fullscreen: IconSource::Svg(FULLSCREEN_SVG),
            fullscreen_exit: IconSource::Svg(FULLSCREEN_EXIT_SVG),
            zoom_in: IconSource::Svg(ZOOM_IN_SVG),
            zoom_out: IconSource::Svg(ZOOM_OUT_SVG),
            info: IconSource::Svg(INFO_SVG),
            warning: IconSource::Svg(WARNING_SVG),
            error: IconSource::Svg(ERROR_SVG),
            eye: IconSource::Svg(EYE_SVG),
            palette: IconSource::Svg(PALETTE_SVG),
            eye_off: IconSource::Svg(EYE_OFF_SVG),
            more_horizontal: IconSource::Svg(MORE_HORIZONTAL_SVG),
            menu: IconSource::Svg(MENU_SVG),
            grid_view: IconSource::Svg(GRID_VIEW_SVG),
            list_view: IconSource::Svg(LIST_VIEW_SVG),
            sidebar: IconSource::Svg(SIDEBAR_SVG),
            filter: IconSource::Svg(FILTER_SVG),
            document: IconSource::Svg(DOCUMENT_SVG),
            document_new: IconSource::Svg(DOCUMENT_NEW_SVG),
            folder: IconSource::Svg(FOLDER_SVG),
            folder_open: IconSource::Svg(FOLDER_OPEN_SVG),
            save: IconSource::Svg(SAVE_SVG),
            download: IconSource::Svg(DOWNLOAD_SVG),
            upload: IconSource::Svg(UPLOAD_SVG),
            play: IconSource::Svg(PLAY_SVG),
            pause: IconSource::Svg(PAUSE_SVG),
            stop: IconSource::Svg(STOP_SVG),
            skip_forward: IconSource::Svg(SKIP_FORWARD_SVG),
            skip_back: IconSource::Svg(SKIP_BACK_SVG),
            bold: IconSource::Svg(BOLD_SVG),
            italic: IconSource::Svg(ITALIC_SVG),
            underline: IconSource::Svg(UNDERLINE_SVG),
            align_left: IconSource::Svg(ALIGN_LEFT_SVG),
            align_center: IconSource::Svg(ALIGN_CENTER_SVG),
            align_right: IconSource::Svg(ALIGN_RIGHT_SVG),
            star: IconSource::Svg(STAR_SVG),
            star_filled: IconSource::Svg(STAR_FILLED_SVG),
            link: IconSource::Svg(LINK_SVG),
            external_link: IconSource::Svg(EXTERNAL_LINK_SVG),
            drag_handle: IconSource::Svg(DRAG_HANDLE_SVG),
            user: IconSource::Svg(USER_SVG),
            lock: IconSource::Svg(LOCK_SVG),
            unlock: IconSource::Svg(UNLOCK_SVG),
            calendar: IconSource::Svg(CALENDAR_SVG),
            clock: IconSource::Svg(CLOCK_SVG),
            pin: IconSource::Svg(PIN_SVG),
        }
    }

    /// A Unicode-glyph icon set that requires neither the `svg` feature nor
    /// pre-loaded textures.
    ///
    /// Useful as a starting point on builds without `svg` (mutate individual
    /// fields to substitute custom [`IconSource::Texture`] or glyph entries).
    pub const fn glyphs() -> Self {
        Self {
            chevron_down: IconSource::Glyph('\u{25BE}'),
            chevron_up: IconSource::Glyph('\u{25B4}'),
            chevron_right: IconSource::Glyph('\u{25B8}'),
            chevron_left: IconSource::Glyph('\u{25C2}'),
            close: IconSource::Glyph('\u{2715}'),
            checkmark: IconSource::Glyph('\u{2713}'),
            disclosure_right: IconSource::Glyph('\u{25B8}'),
            disclosure_down: IconSource::Glyph('\u{25BE}'),
            sort_asc: IconSource::Glyph('\u{25B2}'),
            sort_desc: IconSource::Glyph('\u{25BC}'),
            search: IconSource::Glyph('\u{1F50D}'),
            plus: IconSource::Glyph('+'),
            minus: IconSource::Glyph('\u{2212}'),
            undo: IconSource::Glyph('\u{21B6}'),
            redo: IconSource::Glyph('\u{21B7}'),
            copy: IconSource::Glyph('\u{2398}'),
            cut: IconSource::Glyph('\u{2702}'),
            paste: IconSource::Glyph('\u{1F4CB}'),
            trash: IconSource::Glyph('\u{1F5D1}'),
            refresh: IconSource::Glyph('\u{21BB}'),
            settings: IconSource::Glyph('\u{2699}'),
            arrow_left: IconSource::Glyph('\u{2190}'),
            arrow_right: IconSource::Glyph('\u{2192}'),
            arrow_up: IconSource::Glyph('\u{2191}'),
            arrow_down: IconSource::Glyph('\u{2193}'),
            home: IconSource::Glyph('\u{2302}'),
            fullscreen: IconSource::Glyph('\u{26F6}'),
            fullscreen_exit: IconSource::Glyph('\u{2750}'),
            zoom_in: IconSource::Glyph('+'),
            zoom_out: IconSource::Glyph('\u{2212}'),
            info: IconSource::Glyph('\u{2139}'),
            warning: IconSource::Glyph('\u{26A0}'),
            error: IconSource::Glyph('\u{2297}'),
            eye: IconSource::Glyph('\u{25C9}'),
            palette: IconSource::Glyph('\u{1F3A8}'),
            eye_off: IconSource::Glyph('\u{25CE}'),
            more_horizontal: IconSource::Glyph('\u{22EF}'),
            menu: IconSource::Glyph('\u{2630}'),
            grid_view: IconSource::Glyph('\u{229E}'),
            list_view: IconSource::Glyph('\u{2630}'),
            sidebar: IconSource::Glyph('\u{25E7}'),
            filter: IconSource::Glyph('\u{25BD}'),
            document: IconSource::Glyph('\u{1F4C4}'),
            document_new: IconSource::Glyph('\u{1F4C4}'),
            folder: IconSource::Glyph('\u{1F4C1}'),
            folder_open: IconSource::Glyph('\u{1F4C2}'),
            save: IconSource::Glyph('\u{1F4BE}'),
            download: IconSource::Glyph('\u{2193}'),
            upload: IconSource::Glyph('\u{2191}'),
            play: IconSource::Glyph('\u{25B6}'),
            pause: IconSource::Glyph('\u{23F8}'),
            stop: IconSource::Glyph('\u{25A0}'),
            skip_forward: IconSource::Glyph('\u{23ED}'),
            skip_back: IconSource::Glyph('\u{23EE}'),
            bold: IconSource::Glyph('B'),
            italic: IconSource::Glyph('I'),
            underline: IconSource::Glyph('U'),
            align_left: IconSource::Glyph('\u{2261}'),
            align_center: IconSource::Glyph('\u{2261}'),
            align_right: IconSource::Glyph('\u{2261}'),
            star: IconSource::Glyph('\u{2606}'),
            star_filled: IconSource::Glyph('\u{2605}'),
            link: IconSource::Glyph('\u{1F517}'),
            external_link: IconSource::Glyph('\u{2197}'),
            drag_handle: IconSource::Glyph('\u{22EE}'),
            user: IconSource::Glyph('\u{1F464}'),
            lock: IconSource::Glyph('\u{1F512}'),
            unlock: IconSource::Glyph('\u{1F513}'),
            calendar: IconSource::Glyph('\u{1F4C5}'),
            clock: IconSource::Glyph('\u{1F551}'),
            pin: IconSource::Glyph('\u{1F4CC}'),
        }
    }
}

impl Default for WidgetIcons {
    fn default() -> Self {
        #[cfg(feature = "svg")]
        {
            Self::builtin()
        }
        #[cfg(not(feature = "svg"))]
        {
            Self::glyphs()
        }
    }
}

crate::theme::impl_config_builders!(WidgetIcons);

/// All SVG constants for iteration in tests.
#[cfg(test)]
const ALL_SVGS: &[(&str, &[u8])] = &[
    // Widget chrome
    ("chevron_down", CHEVRON_DOWN_SVG),
    ("chevron_up", CHEVRON_UP_SVG),
    ("chevron_right", CHEVRON_RIGHT_SVG),
    ("chevron_left", CHEVRON_LEFT_SVG),
    ("close", CLOSE_SVG),
    ("checkmark", CHECKMARK_SVG),
    ("disclosure_right", DISCLOSURE_RIGHT_SVG),
    ("disclosure_down", DISCLOSURE_DOWN_SVG),
    ("sort_asc", SORT_ASC_SVG),
    ("sort_desc", SORT_DESC_SVG),
    // Actions
    ("search", SEARCH_SVG),
    ("plus", PLUS_SVG),
    ("minus", MINUS_SVG),
    ("undo", UNDO_SVG),
    ("redo", REDO_SVG),
    ("copy", COPY_SVG),
    ("cut", CUT_SVG),
    ("paste", PASTE_SVG),
    ("trash", TRASH_SVG),
    ("refresh", REFRESH_SVG),
    ("settings", SETTINGS_SVG),
    // Navigation
    ("arrow_left", ARROW_LEFT_SVG),
    ("arrow_right", ARROW_RIGHT_SVG),
    ("arrow_up", ARROW_UP_SVG),
    ("arrow_down", ARROW_DOWN_SVG),
    ("home", HOME_SVG),
    ("fullscreen", FULLSCREEN_SVG),
    ("fullscreen_exit", FULLSCREEN_EXIT_SVG),
    ("zoom_in", ZOOM_IN_SVG),
    ("zoom_out", ZOOM_OUT_SVG),
    // Status
    ("info", INFO_SVG),
    ("warning", WARNING_SVG),
    ("error", ERROR_SVG),
    // View
    ("eye", EYE_SVG),
    ("palette", PALETTE_SVG),
    ("eye_off", EYE_OFF_SVG),
    ("more_horizontal", MORE_HORIZONTAL_SVG),
    ("menu", MENU_SVG),
    ("grid_view", GRID_VIEW_SVG),
    ("list_view", LIST_VIEW_SVG),
    ("sidebar", SIDEBAR_SVG),
    ("filter", FILTER_SVG),
    // File
    ("document", DOCUMENT_SVG),
    ("document_new", DOCUMENT_NEW_SVG),
    ("folder", FOLDER_SVG),
    ("folder_open", FOLDER_OPEN_SVG),
    ("save", SAVE_SVG),
    ("download", DOWNLOAD_SVG),
    ("upload", UPLOAD_SVG),
    // Media
    ("play", PLAY_SVG),
    ("pause", PAUSE_SVG),
    ("stop", STOP_SVG),
    ("skip_forward", SKIP_FORWARD_SVG),
    ("skip_back", SKIP_BACK_SVG),
    // Text formatting
    ("bold", BOLD_SVG),
    ("italic", ITALIC_SVG),
    ("underline", UNDERLINE_SVG),
    ("align_left", ALIGN_LEFT_SVG),
    ("align_center", ALIGN_CENTER_SVG),
    ("align_right", ALIGN_RIGHT_SVG),
    // Misc
    ("star", STAR_SVG),
    ("star_filled", STAR_FILLED_SVG),
    ("link", LINK_SVG),
    ("external_link", EXTERNAL_LINK_SVG),
    ("drag_handle", DRAG_HANDLE_SVG),
    ("user", USER_SVG),
    ("lock", LOCK_SVG),
    ("unlock", UNLOCK_SVG),
    ("calendar", CALENDAR_SVG),
    ("clock", CLOCK_SVG),
    ("pin", PIN_SVG),
];

// =============================================================================
// Ambient WidgetIcons
// =============================================================================

use std::cell::Cell;

thread_local! {
    static AMBIENT_ICONS: Cell<Option<WidgetIcons>> = const { Cell::new(None) };
}

impl WidgetIcons {
    /// Sets the ambient [`WidgetIcons`] for the current thread.
    ///
    /// The `svg` default is [`builtin()`](Self::builtin), so this is only
    /// needed to install a custom icon set (typically in `on_setup`).
    /// Widgets and dev tools retrieve the icons via
    /// [`WidgetIcons::current()`] without needing them passed explicitly.
    pub fn set_current(icons: WidgetIcons) {
        AMBIENT_ICONS.with(|cell| cell.set(Some(icons)));
    }

    /// Returns the ambient [`WidgetIcons`]: the set installed via
    /// [`set_current()`](Self::set_current), or [`builtin()`](Self::builtin)
    /// on `svg` builds. `None` only without the `svg` feature and no
    /// installed set — widgets then fall back to Unicode glyphs.
    pub fn current() -> Option<WidgetIcons> {
        let ambient = AMBIENT_ICONS.with(|cell| cell.get());
        #[cfg(feature = "svg")]
        let ambient = ambient.or(Some(Self::builtin()));
        ambient
    }

    /// Resolves an icon from an optional icon set, falling back to
    /// [`IconSource::glyph`] when `icons` is `None`.
    pub fn resolve(
        icons: Option<WidgetIcons>,
        pick: impl FnOnce(WidgetIcons) -> IconSource,
        fallback: char,
    ) -> IconSource {
        match icons {
            Some(icons) => pick(icons),
            None => IconSource::glyph(fallback),
        }
    }

    /// Resolves an icon from the ambient [`WidgetIcons::current()`] set,
    /// falling back to [`IconSource::glyph`] when no icon set is available.
    pub fn pick_or(pick: impl FnOnce(WidgetIcons) -> IconSource, fallback: char) -> IconSource {
        Self::resolve(Self::current(), pick, fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_constants_are_valid_utf8() {
        for (name, svg) in ALL_SVGS {
            assert!(
                std::str::from_utf8(svg).is_ok(),
                "SVG {name} is not valid UTF-8"
            );
        }
    }

    #[test]
    fn svg_constants_contain_current_color() {
        for (name, svg) in ALL_SVGS {
            let s = std::str::from_utf8(svg).unwrap();
            assert!(
                s.contains("currentColor"),
                "SVG {name} missing currentColor"
            );
        }
    }

    #[test]
    fn widget_icons_is_copy() {
        fn assert_copy<T: Copy>() {}
        assert_copy::<WidgetIcons>();
    }

    #[test]
    fn all_svgs_count() {
        assert_eq!(ALL_SVGS.len(), 71);
    }
}

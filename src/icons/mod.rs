//! Built-in SVG icons for widget chrome and standard UI actions.
//!
//! Provides pre-rasterized icon textures for standard widget elements like
//! chevrons, close buttons, and checkmarks, as well as commonly needed
//! application icons (search, clipboard, navigation, etc.). Icons are
//! rasterized once at application startup via [`WidgetIcons::load()`] and
//! referenced by [`TextureId`](lumina::TextureId) during widget building.
//!
//! # Usage
//!
//! ```ignore
//! // At app init, after renderer is ready:
//! let icons = WidgetIcons::load(&mut renderer, 24);
//!
//! // Use in widgets — color is applied at render time:
//! let close_view = icon(IconSource::Texture(icons.close))
//!     .size(16.0)
//!     .color(Color::WHITE)
//!     .build();
//! ```
//!
//! # Tinting
//!
//! Icons are rasterized in white and tinted at render time via Lumina's
//! template rendering mode. The texture alpha acts as a stencil for the
//! fill color set on the view. This means a single set of textures works
//! with any theme — color is applied dynamically via `icon().color()`.
//!
//! # Icon Categories
//!
//! | Category | Icons |
//! |----------|-------|
//! | **Widget chrome** | checkmark, chevrons, close, disclosure, sort |
//! | **Actions** | search, plus, minus, copy, cut, paste, trash, undo, redo, refresh, save |
//! | **Navigation** | arrows, home, back/forward via arrows, fullscreen, zoom |
//! | **Status** | info, warning, error |
//! | **View** | grid\_view, list\_view, sidebar, eye, eye\_off, filter |
//! | **File** | document, document\_new, folder, folder\_open, save, download, upload |
//! | **Media** | play, pause, stop, skip\_forward, skip\_back |
//! | **Text formatting** | bold, italic, underline, align\_left/center/right |
//! | **Misc** | settings, star, link, external\_link, lock, unlock, user, pin, etc. |

use lumina::TextureId;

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

/// Pre-loaded textures for standard widget and application icons.
///
/// Created via [`WidgetIcons::load()`], which rasterizes embedded SVGs
/// in white at the renderer's current DPI scale. All fields are [`TextureId`]
/// values ready for use with [`IconSource::Texture`](crate::IconSource).
///
/// # Tinting
///
/// Icons are rasterized in white and tinted at render time via template
/// rendering. Set the desired color with `icon(source).color(my_color)`.
/// A single set of textures works across all themes.
///
/// # Categories
///
/// Icons are organized into logical groups. See the [module docs](self) for
/// the full list.
#[derive(Debug, Clone, Copy)]
pub struct WidgetIcons {
    // -- Widget chrome --

    /// Chevron pointing down (select triggers, collapsible headers).
    pub chevron_down: TextureId,
    /// Chevron pointing up (number input increment stepper).
    pub chevron_up: TextureId,
    /// Chevron pointing right (collapsed tree nodes).
    pub chevron_right: TextureId,
    /// Close X (toast dismiss, dialog close).
    pub close: TextureId,
    /// Checkmark (menu checked state).
    pub checkmark: TextureId,
    /// Small disclosure arrow pointing right (submenus, collapsed items).
    pub disclosure_right: TextureId,
    /// Small disclosure arrow pointing down (expanded items).
    pub disclosure_down: TextureId,
    /// Sort ascending arrow (table column headers).
    pub sort_asc: TextureId,
    /// Sort descending arrow (table column headers).
    pub sort_desc: TextureId,

    // -- Actions --

    /// Magnifying glass (search/find).
    pub search: TextureId,
    /// Plus sign (add item).
    pub plus: TextureId,
    /// Minus sign (remove item).
    pub minus: TextureId,
    /// Counter-clockwise arrow (undo).
    pub undo: TextureId,
    /// Clockwise arrow (redo).
    pub redo: TextureId,
    /// Overlapping rectangles (copy).
    pub copy: TextureId,
    /// Scissors (cut).
    pub cut: TextureId,
    /// Clipboard (paste).
    pub paste: TextureId,
    /// Trash can (delete).
    pub trash: TextureId,
    /// Circular arrows (refresh/reload).
    pub refresh: TextureId,
    /// Gear/cog (settings/preferences).
    pub settings: TextureId,

    // -- Navigation --

    /// Arrow pointing left.
    pub arrow_left: TextureId,
    /// Arrow pointing right.
    pub arrow_right: TextureId,
    /// Arrow pointing up.
    pub arrow_up: TextureId,
    /// Arrow pointing down.
    pub arrow_down: TextureId,
    /// House (home/start).
    pub home: TextureId,
    /// Expand corners (enter fullscreen).
    pub fullscreen: TextureId,
    /// Contract corners (exit fullscreen).
    pub fullscreen_exit: TextureId,
    /// Magnifying glass with plus (zoom in).
    pub zoom_in: TextureId,
    /// Magnifying glass with minus (zoom out).
    pub zoom_out: TextureId,

    // -- Status --

    /// Circle with "i" (information).
    pub info: TextureId,
    /// Triangle with "!" (warning).
    pub warning: TextureId,
    /// Circle with X (error).
    pub error: TextureId,

    // -- View --

    /// Eye open (visibility on).
    pub eye: TextureId,
    /// Eye with slash (visibility off).
    pub eye_off: TextureId,
    /// Three horizontal dots (overflow menu).
    pub more_horizontal: TextureId,
    /// Three horizontal lines (hamburger menu).
    pub menu: TextureId,
    /// 2x2 grid of squares (grid view).
    pub grid_view: TextureId,
    /// Lines with bullets (list view).
    pub list_view: TextureId,
    /// Rectangle with left partition (sidebar panel).
    pub sidebar: TextureId,
    /// Funnel (filter).
    pub filter: TextureId,

    // -- File --

    /// Page (generic document/file).
    pub document: TextureId,
    /// Page with plus (new document).
    pub document_new: TextureId,
    /// Closed folder (directory/container).
    pub folder: TextureId,
    /// Open folder (expanded directory).
    pub folder_open: TextureId,
    /// Floppy disk (save).
    pub save: TextureId,
    /// Arrow into tray (download).
    pub download: TextureId,
    /// Arrow from tray (upload).
    pub upload: TextureId,

    // -- Media --

    /// Play triangle.
    pub play: TextureId,
    /// Two vertical bars (pause).
    pub pause: TextureId,
    /// Square (stop).
    pub stop: TextureId,
    /// Triangle with bar (skip forward).
    pub skip_forward: TextureId,
    /// Triangle with bar (skip back).
    pub skip_back: TextureId,

    // -- Text formatting --

    /// Bold B.
    pub bold: TextureId,
    /// Italic I.
    pub italic: TextureId,
    /// Underlined U.
    pub underline: TextureId,
    /// Lines flush left (left alignment).
    pub align_left: TextureId,
    /// Lines centered (center alignment).
    pub align_center: TextureId,
    /// Lines flush right (right alignment).
    pub align_right: TextureId,

    // -- Misc --

    /// Five-pointed star outline (favorite).
    pub star: TextureId,
    /// Five-pointed star filled (active favorite).
    pub star_filled: TextureId,
    /// Chain links (hyperlink).
    pub link: TextureId,
    /// Box with arrow (external link).
    pub external_link: TextureId,
    /// Six-dot grip (drag handle).
    pub drag_handle: TextureId,
    /// Person silhouette (user/account).
    pub user: TextureId,
    /// Closed padlock (locked).
    pub lock: TextureId,
    /// Open padlock (unlocked).
    pub unlock: TextureId,
    /// Calendar page (date picker).
    pub calendar: TextureId,
    /// Clock face (time picker).
    pub clock: TextureId,
    /// Push pin (pinned).
    pub pin: TextureId,
}

impl WidgetIcons {
    /// Rasterizes all built-in icons in white at the given size.
    ///
    /// Call this once after the renderer is initialized. Icons are rasterized
    /// in white and tinted at render time via template rendering — a single
    /// set of textures works with any theme.
    ///
    /// `size` is in logical pixels; the actual texture is scaled by DPI.
    ///
    /// Requires the `svg` feature.
    #[cfg(feature = "svg")]
    pub fn load(
        renderer: &mut lumina::Renderer,
        size: u32,
    ) -> Option<Self> {
        let scale = renderer.scale_factor();
        let mut load = |svg: &[u8]| load_white_svg_renderer(renderer, svg, size, scale);

        Some(Self {
            // Widget chrome
            chevron_down: load(CHEVRON_DOWN_SVG)?,
            chevron_up: load(CHEVRON_UP_SVG)?,
            chevron_right: load(CHEVRON_RIGHT_SVG)?,
            close: load(CLOSE_SVG)?,
            checkmark: load(CHECKMARK_SVG)?,
            disclosure_right: load(DISCLOSURE_RIGHT_SVG)?,
            disclosure_down: load(DISCLOSURE_DOWN_SVG)?,
            sort_asc: load(SORT_ASC_SVG)?,
            sort_desc: load(SORT_DESC_SVG)?,

            // Actions
            search: load(SEARCH_SVG)?,
            plus: load(PLUS_SVG)?,
            minus: load(MINUS_SVG)?,
            undo: load(UNDO_SVG)?,
            redo: load(REDO_SVG)?,
            copy: load(COPY_SVG)?,
            cut: load(CUT_SVG)?,
            paste: load(PASTE_SVG)?,
            trash: load(TRASH_SVG)?,
            refresh: load(REFRESH_SVG)?,
            settings: load(SETTINGS_SVG)?,

            // Navigation
            arrow_left: load(ARROW_LEFT_SVG)?,
            arrow_right: load(ARROW_RIGHT_SVG)?,
            arrow_up: load(ARROW_UP_SVG)?,
            arrow_down: load(ARROW_DOWN_SVG)?,
            home: load(HOME_SVG)?,
            fullscreen: load(FULLSCREEN_SVG)?,
            fullscreen_exit: load(FULLSCREEN_EXIT_SVG)?,
            zoom_in: load(ZOOM_IN_SVG)?,
            zoom_out: load(ZOOM_OUT_SVG)?,

            // Status
            info: load(INFO_SVG)?,
            warning: load(WARNING_SVG)?,
            error: load(ERROR_SVG)?,

            // View
            eye: load(EYE_SVG)?,
            eye_off: load(EYE_OFF_SVG)?,
            more_horizontal: load(MORE_HORIZONTAL_SVG)?,
            menu: load(MENU_SVG)?,
            grid_view: load(GRID_VIEW_SVG)?,
            list_view: load(LIST_VIEW_SVG)?,
            sidebar: load(SIDEBAR_SVG)?,
            filter: load(FILTER_SVG)?,

            // File
            document: load(DOCUMENT_SVG)?,
            document_new: load(DOCUMENT_NEW_SVG)?,
            folder: load(FOLDER_SVG)?,
            folder_open: load(FOLDER_OPEN_SVG)?,
            save: load(SAVE_SVG)?,
            download: load(DOWNLOAD_SVG)?,
            upload: load(UPLOAD_SVG)?,

            // Media
            play: load(PLAY_SVG)?,
            pause: load(PAUSE_SVG)?,
            stop: load(STOP_SVG)?,
            skip_forward: load(SKIP_FORWARD_SVG)?,
            skip_back: load(SKIP_BACK_SVG)?,

            // Text formatting
            bold: load(BOLD_SVG)?,
            italic: load(ITALIC_SVG)?,
            underline: load(UNDERLINE_SVG)?,
            align_left: load(ALIGN_LEFT_SVG)?,
            align_center: load(ALIGN_CENTER_SVG)?,
            align_right: load(ALIGN_RIGHT_SVG)?,

            // Misc
            star: load(STAR_SVG)?,
            star_filled: load(STAR_FILLED_SVG)?,
            link: load(LINK_SVG)?,
            external_link: load(EXTERNAL_LINK_SVG)?,
            drag_handle: load(DRAG_HANDLE_SVG)?,
            user: load(USER_SVG)?,
            lock: load(LOCK_SVG)?,
            unlock: load(UNLOCK_SVG)?,
            calendar: load(CALENDAR_SVG)?,
            clock: load(CLOCK_SVG)?,
            pin: load(PIN_SVG)?,
        })
    }

    /// Rasterizes all built-in icons for headless/testing contexts.
    ///
    /// Equivalent to [`load()`](Self::load) but works with a
    /// [`HeadlessContext`](lumina::backend::headless::HeadlessContext) instead
    /// of a windowed [`Renderer`](lumina::Renderer).
    ///
    /// `scale_factor` is the DPI multiplier (typically `1.0` for tests).
    ///
    /// Requires the `svg` feature.
    #[cfg(feature = "svg")]
    pub fn load_headless(
        ctx: &mut lumina::backend::headless::HeadlessContext,
        size: u32,
        scale_factor: f32,
    ) -> Option<Self> {
        tracing::debug!(size, scale_factor, "Loading widget icons (headless)");
        let mut load = |svg: &[u8]| load_white_svg_headless(ctx, svg, size, scale_factor);

        Some(Self {
            // Widget chrome
            chevron_down: load(CHEVRON_DOWN_SVG)?,
            chevron_up: load(CHEVRON_UP_SVG)?,
            chevron_right: load(CHEVRON_RIGHT_SVG)?,
            close: load(CLOSE_SVG)?,
            checkmark: load(CHECKMARK_SVG)?,
            disclosure_right: load(DISCLOSURE_RIGHT_SVG)?,
            disclosure_down: load(DISCLOSURE_DOWN_SVG)?,
            sort_asc: load(SORT_ASC_SVG)?,
            sort_desc: load(SORT_DESC_SVG)?,

            // Actions
            search: load(SEARCH_SVG)?,
            plus: load(PLUS_SVG)?,
            minus: load(MINUS_SVG)?,
            undo: load(UNDO_SVG)?,
            redo: load(REDO_SVG)?,
            copy: load(COPY_SVG)?,
            cut: load(CUT_SVG)?,
            paste: load(PASTE_SVG)?,
            trash: load(TRASH_SVG)?,
            refresh: load(REFRESH_SVG)?,
            settings: load(SETTINGS_SVG)?,

            // Navigation
            arrow_left: load(ARROW_LEFT_SVG)?,
            arrow_right: load(ARROW_RIGHT_SVG)?,
            arrow_up: load(ARROW_UP_SVG)?,
            arrow_down: load(ARROW_DOWN_SVG)?,
            home: load(HOME_SVG)?,
            fullscreen: load(FULLSCREEN_SVG)?,
            fullscreen_exit: load(FULLSCREEN_EXIT_SVG)?,
            zoom_in: load(ZOOM_IN_SVG)?,
            zoom_out: load(ZOOM_OUT_SVG)?,

            // Status
            info: load(INFO_SVG)?,
            warning: load(WARNING_SVG)?,
            error: load(ERROR_SVG)?,

            // View
            eye: load(EYE_SVG)?,
            eye_off: load(EYE_OFF_SVG)?,
            more_horizontal: load(MORE_HORIZONTAL_SVG)?,
            menu: load(MENU_SVG)?,
            grid_view: load(GRID_VIEW_SVG)?,
            list_view: load(LIST_VIEW_SVG)?,
            sidebar: load(SIDEBAR_SVG)?,
            filter: load(FILTER_SVG)?,

            // File
            document: load(DOCUMENT_SVG)?,
            document_new: load(DOCUMENT_NEW_SVG)?,
            folder: load(FOLDER_SVG)?,
            folder_open: load(FOLDER_OPEN_SVG)?,
            save: load(SAVE_SVG)?,
            download: load(DOWNLOAD_SVG)?,
            upload: load(UPLOAD_SVG)?,

            // Media
            play: load(PLAY_SVG)?,
            pause: load(PAUSE_SVG)?,
            stop: load(STOP_SVG)?,
            skip_forward: load(SKIP_FORWARD_SVG)?,
            skip_back: load(SKIP_BACK_SVG)?,

            // Text formatting
            bold: load(BOLD_SVG)?,
            italic: load(ITALIC_SVG)?,
            underline: load(UNDERLINE_SVG)?,
            align_left: load(ALIGN_LEFT_SVG)?,
            align_center: load(ALIGN_CENTER_SVG)?,
            align_right: load(ALIGN_RIGHT_SVG)?,

            // Misc
            star: load(STAR_SVG)?,
            star_filled: load(STAR_FILLED_SVG)?,
            link: load(LINK_SVG)?,
            external_link: load(EXTERNAL_LINK_SVG)?,
            drag_handle: load(DRAG_HANDLE_SVG)?,
            user: load(USER_SVG)?,
            lock: load(LOCK_SVG)?,
            unlock: load(UNLOCK_SVG)?,
            calendar: load(CALENDAR_SVG)?,
            clock: load(CLOCK_SVG)?,
            pin: load(PIN_SVG)?,
        })
    }
}

/// Rasterizes an SVG with `currentColor` replaced by white (windowed renderer).
#[cfg(feature = "svg")]
fn load_white_svg_renderer(
    renderer: &mut lumina::Renderer,
    svg_data: &[u8],
    size: u32,
    scale: f32,
) -> Option<TextureId> {
    let svg_str = std::str::from_utf8(svg_data).ok()?;
    let colored = svg_str.replace("currentColor", "#ffffff");

    renderer
        .load_svg_texture(colored.as_bytes(), size, size, scale, None)?
        .ok()
}

/// Rasterizes an SVG with `currentColor` replaced by white (headless context).
#[cfg(feature = "svg")]
fn load_white_svg_headless(
    ctx: &mut lumina::backend::headless::HeadlessContext,
    svg_data: &[u8],
    size: u32,
    scale: f32,
) -> Option<TextureId> {
    let svg_str = std::str::from_utf8(svg_data).ok()?;
    let colored = svg_str.replace("currentColor", "#ffffff");

    ctx.load_svg_texture(colored.as_bytes(), size, size, scale, None)?
        .ok()
}

/// All SVG constants for iteration in tests.
#[cfg(test)]
const ALL_SVGS: &[(&str, &[u8])] = &[
    // Widget chrome
    ("chevron_down", CHEVRON_DOWN_SVG),
    ("chevron_up", CHEVRON_UP_SVG),
    ("chevron_right", CHEVRON_RIGHT_SVG),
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
    /// Call this once after loading icons (typically in `on_setup`). Widgets
    /// and dev tools can then retrieve the icons via [`WidgetIcons::current()`]
    /// without needing them passed explicitly.
    pub fn set_current(icons: WidgetIcons) {
        AMBIENT_ICONS.with(|cell| cell.set(Some(icons)));
    }

    /// Returns the ambient [`WidgetIcons`], if set via [`set_current()`](Self::set_current).
    pub fn current() -> Option<WidgetIcons> {
        AMBIENT_ICONS.with(|cell| cell.get())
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
        assert_eq!(ALL_SVGS.len(), 69);
    }
}

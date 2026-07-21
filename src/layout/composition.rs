//! Page-composition widgets — reusable page structures assembled from the
//! layout primitives and the responsive layer, so apps stop rebuilding
//! sidebar/form/master-detail scaffolding by hand.
//!
//! Design of record: `docs/COMPOSITION_WIDGETS_PLAN.md`.

use lumina::{AlignItems, FlexDirection, GridTrack, Style, View};

use super::{label, section, vstack};
use crate::theme::ThemeContext;
use crate::{SizeClass, safe_area_insets, width_class};

/// Default content cap — a readable measure that keeps body content from
/// stretching across an ultrawide display.
const DEFAULT_MAX_WIDTH: f32 = 960.0;

/// A page body wrapper: caps content width, centers it horizontally, and keeps
/// it off the window edges with density-scaled padding plus the platform
/// safe-area.
///
/// Above the cap the content centers and the side margins grow; below it the
/// content fills the available width. Every other composition sits inside one.
///
/// # Example
///
/// ```ignore
/// page(
///     vstack([heading, body_text]).gap(spacing.md).build(),
/// )
/// .max_width(720.0)
/// .build()
/// ```
pub struct PageContainer {
    content: View,
    max_width: f32,
}

/// Wraps `content` in a [`PageContainer`] with the default content cap.
pub fn page(content: impl Into<View>) -> PageContainer {
    PageContainer {
        content: content.into(),
        max_width: DEFAULT_MAX_WIDTH,
    }
}

impl PageContainer {
    /// Sets the width the content caps at. Above this the content centers with
    /// growing side margins; below it the content fills. Default: 960.
    pub fn max_width(mut self, px: f32) -> Self {
        self.max_width = px;
        self
    }

    /// Builds the wrapper as a [`View`].
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        // Base gutter scales with the theme's density; the safe-area insets
        // add on top per edge so content clears the notch / on-screen keyboard.
        let pad = theme.spacing().lg * theme.density().scale;
        let safe = safe_area_insets();

        // Inner column: caps at `max_width`, fills below it, padded off the
        // edges. Wraps the content rather than restyling it, so the content
        // keeps its own layout.
        let inner = View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .width_percent(100.0)
                    .max_width(self.max_width)
                    .padding_edges(
                        pad + safe.top,
                        pad + safe.right,
                        pad + safe.bottom,
                        pad + safe.left,
                    ),
            )
            .children(vec![self.content]);

        // Outer column fills the window and centers the inner on the cross
        // axis — once `max_width` caps the inner, the leftover space becomes
        // the side margins.
        View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .width_percent(100.0)
                    .height_percent(100.0)
                    .align(AlignItems::Center),
            )
            .children(vec![inner])
    }
}

impl From<PageContainer> for View {
    fn from(container: PageContainer) -> Self {
        container.build()
    }
}

// =============================================================================
// FormLayout
// =============================================================================

/// One entry in a [`FormLayout`]: either a labelled field or a section header.
///
/// The field content is boxed so the two variants stay close in size — a
/// `View` is large, and a form is mostly sections-and-fields in one `Vec`.
enum FormRow {
    Field { label: String, content: Box<View> },
    Section(String),
}

/// A labelled form whose label/field pairs align on a shared gutter when the
/// viewport is wide, and stack (label above field) when it is
/// [`Compact`](SizeClass::Compact).
///
/// Wide layouts use a CSS Grid whose first track is `Auto` — the engine sizes
/// the label column to the widest label, so the gutter aligns for free with no
/// measurement pass. `columns_when_wide(2)` lays two label/field pairs per row
/// (`[Auto, Fr, Auto, Fr]`); section headers span the full width.
///
/// # Example
///
/// ```ignore
/// form()
///     .field("Name", text_input(&name))
///     .field("Email", text_input(&email))
///     .section("Notes")
///     .field("Body", text_area(&notes))
///     .columns_when_wide(2)
///     .build()
/// ```
pub struct FormLayout {
    rows: Vec<FormRow>,
    columns_when_wide: usize,
}

/// Starts an empty [`FormLayout`]. Add rows with
/// [`field`](FormLayout::field) and [`section`](FormLayout::section).
pub fn form() -> FormLayout {
    FormLayout {
        rows: Vec::new(),
        columns_when_wide: 1,
    }
}

impl FormLayout {
    /// Appends a labelled field. `content` is the input (or any view) the
    /// label describes.
    pub fn field(mut self, label: impl Into<String>, content: impl Into<View>) -> Self {
        self.rows.push(FormRow::Field {
            label: label.into(),
            content: Box::new(content.into()),
        });
        self
    }

    /// Appends a section header spanning the full width, grouping the fields
    /// that follow it.
    pub fn section(mut self, title: impl Into<String>) -> Self {
        self.rows.push(FormRow::Section(title.into()));
        self
    }

    /// Sets how many label/field pairs sit per row when the viewport is wide
    /// (Regular or Expanded). Compact always stacks to one column. Clamped to
    /// at least 1; default 1.
    pub fn columns_when_wide(mut self, columns: usize) -> Self {
        self.columns_when_wide = columns.max(1);
        self
    }

    /// Builds the form as a [`View`]. Reads [`width_class()`], so a build that
    /// uses `form()` re-runs when the viewport crosses a breakpoint.
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        let sp = theme.spacing();

        if width_class() == SizeClass::Compact {
            // One column: each field is its label stacked above its content
            // (the `field()` shape), section titles are headings.
            let children = self.rows.into_iter().map(|row| match row {
                FormRow::Field {
                    label: text,
                    content,
                } => vstack([label(text).caption().build(), *content])
                    .gap(sp.xs)
                    .build(),
                FormRow::Section(title) => section(title).build(),
            });
            // Fill the container width so fields stretch rather than sizing to
            // content — a form owns its width instead of relying on a
            // stretching parent.
            vstack(children)
                .gap(sp.md)
                .build()
                .with_style(|s| s.width_percent(100.0))
        } else {
            // Wide: `[Auto, Fr]` per column pair. Items flow row-major into the
            // cells; a section header spans every column to force its own row.
            let cols = self.columns_when_wide;
            let tracks: Vec<GridTrack> = (0..cols)
                .flat_map(|_| [GridTrack::Auto, GridTrack::Fr(1.0)])
                .collect();
            let span = (cols * 2) as u16;
            let items: Vec<View> = self
                .rows
                .into_iter()
                .flat_map(|row| match row {
                    FormRow::Field {
                        label: text,
                        content,
                    } => vec![label(text).caption().build(), *content],
                    FormRow::Section(title) => {
                        vec![
                            section(title)
                                .build()
                                .with_style(move |s| s.grid_column_span(span)),
                        ]
                    }
                })
                .collect();

            // Fill the container width so the `Fr` field tracks resolve
            // against real free space; without this the grid sizes to content
            // and the field columns collapse to zero.
            View::new()
                .style(
                    Style::new()
                        .grid_columns(tracks)
                        .width_percent(100.0)
                        .row_gap(sp.md)
                        .column_gap(sp.md),
                )
                .children(items)
        }
    }
}

impl From<FormLayout> for View {
    fn from(form: FormLayout) -> Self {
        form.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_builds_and_converts() {
        let _: View = page(View::new()).build();
        let _: View = page(View::new()).into();
    }

    #[test]
    fn default_max_width_is_applied() {
        // The default is the readable-measure cap; the setter overrides it.
        assert_eq!(page(View::new()).max_width, DEFAULT_MAX_WIDTH);
        assert_eq!(page(View::new()).max_width(720.0).max_width, 720.0);
    }

    #[test]
    fn form_accumulates_rows_and_columns() {
        let f = form()
            .field("Name", View::new())
            .section("Contact")
            .field("Email", View::new())
            .columns_when_wide(2);
        assert_eq!(f.rows.len(), 3);
        assert_eq!(f.columns_when_wide, 2);
        assert!(matches!(f.rows[0], FormRow::Field { .. }));
        assert!(matches!(f.rows[1], FormRow::Section(_)));
    }

    #[test]
    fn form_columns_clamp_to_at_least_one() {
        assert_eq!(form().columns_when_wide(0).columns_when_wide, 1);
        assert_eq!(form().columns_when_wide(3).columns_when_wide, 3);
    }

    #[test]
    fn form_builds_in_both_layouts() {
        use crate::{Viewport, viewport};

        // Compact stacks; wide grids. Both must build without panicking; the
        // structural difference is covered by the golden scenes.
        viewport().set(Viewport {
            width: 480.0,
            height: 800.0,
        });
        let _: View = form().field("Name", View::new()).build();

        viewport().set(Viewport {
            width: 1200.0,
            height: 800.0,
        });
        let _: View = form()
            .field("Name", View::new())
            .section("More")
            .field("Email", View::new())
            .columns_when_wide(2)
            .into();
    }
}

//! Per-subtree and per-control size tiers ([`ControlSize`]).
//!
//! Separate from [`Density`](super::Density), which scales an entire
//! application for accessibility or platform target sizes, `ControlSize`
//! expresses structural hierarchy within a single window: dense toolbars and
//! inspectors ([`ControlSize::Small`]), standard forms and dialogs
//! ([`ControlSize::Regular`]), and prominent calls to action
//! ([`ControlSize::Large`]).

use std::cell::RefCell;

use super::{TextMetrics, TextTier, Theme};

/// Size tier for interactive controls within a window or subtree.
///
/// Apply across an entire panel or toolbar with [`with_control_size`], or
/// override an individual widget via its `.size(...)` builder method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ControlSize {
    /// Compact chrome size for panel headers, toolbars, and dense inspectors.
    Small,
    /// Standard form and dialog control size from the active theme.
    #[default]
    Regular,
    /// Prominent size for hero actions, onboarding CTAs, and spacious forms.
    Large,
}

/// Resolved scaling and typography parameters for one [`ControlSize`] tier.
///
/// Returned by [`Theme::control_size_metrics`]. Themes with authored compact
/// or large control proportions can override that method; the default derives
/// every tier from the theme's base dimensions and type ramp so all controls
/// in a row share exact heights.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ControlSizeMetrics {
    /// Multiplier applied to row-height controls (`Button`, `Select`,
    /// `TextInput`, `NumberInput`, `SegmentedControl`, `Tabs`, `Chip`,
    /// `IconButton`, `MenuButton`).
    pub height_scale: f32,
    /// Multiplier applied to control padding and interior gaps.
    pub padding_scale: f32,
    /// Multiplier applied to compact indicator geometries (`Checkbox`,
    /// `Toggle`, `RadioGroup`, `Slider`, `ColorSwatch`).
    pub geometry_scale: f32,
    /// Optional replacement typography tier (e.g. `Some(TextTier::Callout)`
    /// for [`ControlSize::Small`]). When `None`, the control keeps its own
    /// theme tier and applies [`font_size_delta`](Self::font_size_delta).
    pub text_tier: Option<TextTier>,
    /// Additive font-size offset in logical pixels applied when
    /// [`text_tier`](Self::text_tier) is `None`.
    pub font_size_delta: f32,
}

impl ControlSizeMetrics {
    /// Applies `f` to `self` in place and returns the updated metrics.
    #[inline]
    #[must_use]
    pub fn with(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }

    /// Default sizing parameters for `size`.
    pub const fn default_for(size: ControlSize) -> Self {
        match size {
            ControlSize::Small => Self {
                height_scale: 0.78,
                padding_scale: 0.70,
                geometry_scale: 0.85,
                text_tier: Some(TextTier::Callout),
                font_size_delta: 0.0,
            },
            ControlSize::Regular => Self {
                height_scale: 1.0,
                padding_scale: 1.0,
                geometry_scale: 1.0,
                text_tier: None,
                font_size_delta: 0.0,
            },
            ControlSize::Large => Self {
                height_scale: 1.22,
                padding_scale: 1.25,
                geometry_scale: 1.20,
                text_tier: None,
                font_size_delta: 2.0,
            },
        }
    }

    /// Resolves control typography from `theme` and the widget's regular `base`
    /// metrics.
    pub fn resolve_font(&self, theme: &dyn Theme, base: TextMetrics) -> TextMetrics {
        if let Some(tier) = self.text_tier {
            theme.text_style(tier)
        } else if self.font_size_delta != 0.0 {
            base.with_size((base.size + self.font_size_delta).max(1.0))
        } else {
            base
        }
    }

    /// Resolves row-control height for `base_height` at `density_scale`,
    /// guaranteeing enough vertical clearance for `font`.
    pub fn resolve_row_height(
        &self,
        base_height: f32,
        font: TextMetrics,
        density_scale: f32,
    ) -> f32 {
        if (self.height_scale - 1.0).abs() < f32::EPSILON {
            base_height * density_scale
        } else {
            (base_height * self.height_scale)
                .round()
                .max(font.size + 10.0)
                * density_scale
        }
    }

    /// Resolves control padding for `base_padding` at `density_scale`,
    /// clamped to `min_px` when scaled away from 1.0.
    pub fn resolve_padding(&self, base_padding: f32, min_px: f32, density_scale: f32) -> f32 {
        if (self.padding_scale - 1.0).abs() < f32::EPSILON {
            base_padding * density_scale
        } else {
            (base_padding * self.padding_scale).round().max(min_px) * density_scale
        }
    }

    /// Resolves an indicator or square dimension for `base` at `density_scale`.
    pub fn resolve_dimension(&self, base: f32, density_scale: f32) -> f32 {
        if (self.geometry_scale - 1.0).abs() < f32::EPSILON {
            base * density_scale
        } else {
            (base * self.geometry_scale).round() * density_scale
        }
    }
}

/// Theme-resolved metrics and typography for a single [`ControlSize`] tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ResolvedControlSize {
    pub metrics: ControlSizeMetrics,
    pub font: TextMetrics,
}

/// Pre-resolved [`ControlSize`] table for a control's base typography.
///
/// Snapshotted during `from_theme(theme)` so builder methods (`.theme(...)`,
/// `.size(...)`) compose in any order without holding `&dyn Theme`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ControlSizeSet {
    small: ResolvedControlSize,
    regular: ResolvedControlSize,
    large: ResolvedControlSize,
}

impl ControlSizeSet {
    pub fn from_theme(theme: &dyn Theme, base_tier: TextTier) -> Self {
        let base_font = theme.text_style(base_tier);
        let resolve = |size: ControlSize| {
            let metrics = theme.control_size_metrics(size);
            let font = metrics.resolve_font(theme, base_font);
            ResolvedControlSize { metrics, font }
        };
        Self {
            small: resolve(ControlSize::Small),
            regular: resolve(ControlSize::Regular),
            large: resolve(ControlSize::Large),
        }
    }

    pub fn get(&self, size: ControlSize) -> ResolvedControlSize {
        match size {
            ControlSize::Small => self.small,
            ControlSize::Regular => self.regular,
            ControlSize::Large => self.large,
        }
    }
}

thread_local! {
    static CONTROL_SIZE_STACK: RefCell<Vec<ControlSize>> = const { RefCell::new(Vec::new()) };
}

/// Returns the ambient [`ControlSize`] active in the current build scope,
/// defaulting to [`ControlSize::Regular`].
pub fn current_control_size() -> ControlSize {
    CONTROL_SIZE_STACK.with(|stack| {
        stack
            .borrow()
            .last()
            .copied()
            .unwrap_or(ControlSize::Regular)
    })
}

/// RAII guard that pops a pushed [`ControlSize`] on drop (including on panic).
pub(crate) struct ControlSizeGuard {
    _priv: (),
}

impl Drop for ControlSizeGuard {
    fn drop(&mut self) {
        let _ = CONTROL_SIZE_STACK.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

/// Pushes `size` onto the ambient [`ControlSize`] stack until the returned
/// guard drops.
pub(crate) fn enter_control_size(size: ControlSize) -> ControlSizeGuard {
    CONTROL_SIZE_STACK.with(|stack| stack.borrow_mut().push(size));
    ControlSizeGuard { _priv: () }
}

/// Builds a subtree with `size` as the ambient [`ControlSize`].
///
/// Every interactive control built inside `build` — including nested
/// [`component`](crate::component()) subtrees (across both initial and partial
/// rebuilds) and anchored [`Popover`](crate::overlay::Popover) panels —
/// inherits `size` unless it sets an explicit `.size(...)` override.
/// Presentations (`Modal`, `Sheet`, `Drawer`, `Fullscreen`) reset to
/// [`ControlSize::Regular`] unless their own content calls `with_control_size`.
pub fn with_control_size<T>(size: ControlSize, build: impl FnOnce() -> T) -> T {
    let _guard = enter_control_size(size);
    build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DefaultTheme, FrostedTheme};
    use crate::widgets::{
        IconSource, NumberInputState, TextFieldState, button, checkbox, chip, icon_button,
        number_input, radio_button, segmented_control_static, select_static, slider, tabs_static,
        text_input, toggle,
    };
    use lumina::layout::ViewTree;
    use lumina::{Dimension, Signal};

    fn root_height(view: lumina::View) -> f32 {
        let id = view.id();
        let tree = ViewTree::new(view).expect("view tree");
        match tree.get_style(id).expect("root style").height {
            Dimension::Px(h) => h,
            other => panic!("expected fixed height in px, got {other:?}"),
        }
    }

    #[test]
    fn ambient_control_size_nests_and_unwinds_on_panic() {
        assert_eq!(current_control_size(), ControlSize::Regular);
        with_control_size(ControlSize::Small, || {
            assert_eq!(current_control_size(), ControlSize::Small);
            with_control_size(ControlSize::Large, || {
                assert_eq!(current_control_size(), ControlSize::Large);
            });
            assert_eq!(current_control_size(), ControlSize::Small);
        });
        assert_eq!(current_control_size(), ControlSize::Regular);

        let result = std::panic::catch_unwind(|| {
            with_control_size(ControlSize::Small, || {
                assert_eq!(current_control_size(), ControlSize::Small);
                panic!("unwind test");
            });
        });
        assert!(result.is_err());
        assert_eq!(current_control_size(), ControlSize::Regular);
    }

    #[test]
    fn row_controls_share_exact_height_across_all_tiers() {
        let theme = FrostedTheme::new();
        let tf = TextFieldState::new("hello");
        let num = NumberInputState::new(42.0);

        for size in [ControlSize::Small, ControlSize::Regular, ControlSize::Large] {
            let (btn_h, sel_h, inp_h, num_h, seg_h, icon_h) = with_control_size(size, || {
                (
                    root_height(button("Save").theme(&theme).build()),
                    root_height(select_static(&["A", "B"], Some(0)).theme(&theme).build()),
                    root_height(text_input(&tf).theme(&theme).build()),
                    root_height(number_input(&num).theme(&theme).build()),
                    root_height(
                        segmented_control_static(&["A", "B"], Some(0))
                            .theme(&theme)
                            .build(),
                    ),
                    root_height(
                        icon_button(IconSource::glyph('✕'), "Close")
                            .theme(&theme)
                            .build(),
                    ),
                )
            });

            assert_eq!(sel_h, btn_h, "Select vs Button at {size:?}");
            assert_eq!(inp_h, btn_h, "TextInput vs Button at {size:?}");
            assert_eq!(num_h, btn_h, "NumberInput vs Button at {size:?}");
            assert_eq!(seg_h, btn_h, "SegmentedControl vs Button at {size:?}");
            assert_eq!(icon_h, btn_h, "IconButton vs Button at {size:?}");
        }

        let small_h = root_height(
            button("Save")
                .theme(&theme)
                .size(ControlSize::Small)
                .build(),
        );
        let reg_h = root_height(button("Save").theme(&theme).build());
        let large_h = root_height(
            button("Save")
                .theme(&theme)
                .size(ControlSize::Large)
                .build(),
        );
        assert!(small_h < reg_h && reg_h < large_h);
    }

    #[test]
    fn explicit_size_overrides_ambient_scope() {
        let theme = FrostedTheme::new();
        let reg_h = root_height(button("Ok").theme(&theme).build());
        let small_h = root_height(button("Ok").theme(&theme).size(ControlSize::Small).build());

        let (ambient_h, overridden_h) = with_control_size(ControlSize::Small, || {
            (
                root_height(button("Ok").theme(&theme).build()),
                root_height(
                    button("Ok")
                        .theme(&theme)
                        .size(ControlSize::Regular)
                        .build(),
                ),
            )
        });
        assert_eq!(ambient_h, small_h);
        assert_eq!(overridden_h, reg_h);
    }

    #[test]
    fn select_honors_theme_density_scale() {
        let mut dense = DefaultTheme::new();
        dense.density.scale = 0.85;

        for size in [ControlSize::Small, ControlSize::Regular, ControlSize::Large] {
            let btn_h = root_height(button("Go").theme(&dense).size(size).build());
            let sel_h = root_height(
                select_static(&["One", "Two"], Some(0))
                    .theme(&dense)
                    .size(size)
                    .build(),
            );
            assert_eq!(
                sel_h, btn_h,
                "Select must match Button under density.scale = 0.85 at {size:?}"
            );
        }
    }

    #[test]
    fn indicator_and_auxiliary_controls_scale_with_control_size() {
        let theme = FrostedTheme::new();
        let on = Signal::new(true);
        let val = Signal::new(50.0);

        let small_chip = root_height(chip("Tag").theme(&theme).size(ControlSize::Small).build());
        let reg_chip = root_height(chip("Tag").theme(&theme).build());
        let large_chip = root_height(chip("Tag").theme(&theme).size(ControlSize::Large).build());
        assert!(small_chip < reg_chip && reg_chip < large_chip);

        let small_slider = root_height(slider(&val).theme(&theme).size(ControlSize::Small).build());
        let reg_slider = root_height(slider(&val).theme(&theme).build());
        let large_slider = root_height(slider(&val).theme(&theme).size(ControlSize::Large).build());
        assert!(small_slider < reg_slider && reg_slider < large_slider);

        // Smoke-build Checkbox, Toggle, RadioButton, Tabs across all tiers.
        for size in [ControlSize::Small, ControlSize::Regular, ControlSize::Large] {
            with_control_size(size, || {
                let _ = checkbox(true, "Opt").theme(&theme).build();
                let _ = toggle(&on, "Flag").theme(&theme).build();
                let _ = radio_button("A", true).theme(&theme).build();
                let _ = tabs_static(&["One", "Two"], 0).theme(&theme).build();
            });
        }
    }

    #[test]
    fn component_preserves_ambient_control_size_on_partial_rebuild() {
        let theme = FrostedTheme::new();
        let label_sig = Signal::new("v1");
        let small_h = root_height(button("v1").theme(&theme).size(ControlSize::Small).build());

        let initial = with_control_size(ControlSize::Small, || {
            let label_sig = label_sig.clone();
            let theme = theme.clone();
            crate::component("control-size-partial-rebuild-test", move || {
                button(label_sig.get()).theme(&theme).build()
            })
        });
        assert_eq!(root_height(initial), small_h);

        // Trigger partial rebuild OUTSIDE the with_control_size block.
        assert_eq!(current_control_size(), ControlSize::Regular);
        label_sig.set("v2");
        let patched = crate::component::take_pending_view("control-size-partial-rebuild-test")
            .expect("component should emit dirty update");
        assert_eq!(
            root_height(patched),
            small_h,
            "partial component rebuild must keep captured ControlSize::Small"
        );
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_button_and_color_swatch_honor_control_size() {
        let theme = FrostedTheme::new();
        let small_btn_h = root_height(button("Ok").theme(&theme).size(ControlSize::Small).build());

        let swatch_state = crate::widgets::ColorSwatchState::new(lumina::Color::WHITE);
        let small_swatch = root_height(
            crate::widgets::color_swatch(&swatch_state)
                .control_size(ControlSize::Small)
                .build(),
        );
        let reg_swatch = root_height(crate::widgets::color_swatch(&swatch_state).build());
        let large_swatch = root_height(
            crate::widgets::color_swatch(&swatch_state)
                .control_size(ControlSize::Large)
                .build(),
        );
        assert!(small_swatch < reg_swatch && reg_swatch < large_swatch);

        let mb_view = crate::widgets::menu_button(IconSource::glyph('⋯'), "More")
            .theme(&theme)
            .size(ControlSize::Small)
            .build();
        let tree = ViewTree::new(mb_view).expect("menu_button tree");
        let trigger_h = tree
            .root()
            .child_views()
            .first()
            .and_then(|v| tree.get_style(v.id()))
            .map(|s| match s.height {
                Dimension::Px(h) => h,
                other => panic!("expected fixed px height, got {other:?}"),
            })
            .expect("menu_button trigger height");
        assert_eq!(trigger_h, small_btn_h);
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn popover_inherits_ambient_control_size() {
        let open = Signal::new(true);
        let view = with_control_size(ControlSize::Small, || {
            crate::overlay::Popover::new(&open)
                .trigger(button("Open").build())
                .content(|| button("Inside").build())
                .build()
        });
        let tree = ViewTree::new(view).expect("popover tree");
        let (_, _, reg, _) = tree
            .query_user_data::<crate::overlay::OverlayRegistration>()
            .next()
            .expect("popover registration");
        match reg {
            crate::overlay::OverlayRegistration::Popover(p) => {
                assert_eq!(p.control_size, ControlSize::Small);
            }
            _ => panic!("expected PopoverRegistration"),
        }
    }
}

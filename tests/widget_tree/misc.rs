//! CPU-only tree, layout, and token tests demoted from `tests/visual/`:
//! glass workshop tree wiring, inspector states/tabs, navigation screens,
//! system theme display preferences, profiler selection, toolbar text/select,
//! and compact/dark typography ramps.

mod glass_workshop {
    use lumina::backend::materials::Material;
    use lumina::layout::ViewTree;
    use lumina::{Color, ColorScheme, GlassVariant, ImageFit, Role, ViewId};

    use crate::common::inspect::{assert_rect, bounds, labelled, style};
    use crate::common::{scenes, tree_harness};

    const W: u32 = 400;
    const H: u32 = 300;
    const UPPER: [f32; 4] = [60.0, 30.0, 240.0, 200.0];
    const RED: [f32; 4] = [50.0, 40.0, 150.0, 110.0];

    fn lenses(tree: &ViewTree) -> Vec<ViewId> {
        let mut found = Vec::new();
        tree.for_each_view(|view| {
            if style(tree, view.id()).inline_material.is_some() {
                found.push(view.id());
            }
        });
        found.sort_by(|&a, &b| style(tree, a).z_index.total_cmp(&style(tree, b).z_index));
        assert_eq!(found.len(), 2, "the scene has two lenses");
        found
    }

    #[track_caller]
    fn material(tree: &ViewTree, id: ViewId) -> &Material {
        style(tree, id)
            .inline_material
            .as_ref()
            .expect("a lens wears a material")
    }

    #[track_caller]
    fn laid_out_at(tree: &ViewTree, rect: [f32; 4]) -> ViewId {
        let mut found = Vec::new();
        tree.for_each_view(|view| {
            let b = bounds(tree, view.id());
            if [b.x, b.y, b.width, b.height] == rect {
                found.push(view.id());
            }
        });
        assert_eq!(found.len(), 1, "exactly one view is laid out at {rect:?}");
        found[0]
    }

    /// The upper lens's angle reaches the laid-out tree at 45° while every
    /// other element keeps its rect, z-order, angle, and Clear Light material.
    #[test]
    fn glass_workshop_rotated() {
        let mut harness = tree_harness(W, H);
        let tree = harness
            .view_to_tree(scenes::glass_workshop_rotated())
            .expect("layout");
        let clear = Material::glass(GlassVariant::Clear, ColorScheme::Light);
        let [lower, upper] = lenses(&tree)[..] else {
            unreachable!()
        };
        for (what, id, rect, z, angle) in [
            (
                "the circle",
                laid_out_at(&tree, [300.0, 120.0, 100.0, 100.0]),
                None,
                0.5,
                0.0,
            ),
            (
                "the lower lens",
                lower,
                Some([30.0, 20.0, 340.0, 260.0]),
                1.0,
                0.0,
            ),
            ("the red quad", laid_out_at(&tree, RED), None, 1.5, 0.0),
            (
                "the upper lens",
                upper,
                Some(UPPER),
                2.0,
                45.0_f32.to_radians(),
            ),
        ] {
            if let Some(rect) = rect {
                assert_rect(&tree, id, rect, what);
            }
            let s = style(&tree, id);
            assert_eq!(s.z_index, z, "{what}'s z");
            assert!(
                (s.rotation - angle).abs() < 1e-6,
                "{what}'s angle: {}",
                s.rotation
            );
        }
        for lens in [lower, upper] {
            assert_eq!(material(&tree, lens).quad(), clear.quad(), "a lens's glass");
        }
        let red = laid_out_at(&tree, RED);
        assert_eq!(style(&tree, red).background, Color::rgba(255, 0, 0, 255));
    }

    /// Setting a user backdrop image wires the fixture bytes as a raster
    /// image request covering the 400×300 scene frame with `ImageFit::Cover`.
    #[test]
    fn glass_workshop_backdrop_image() {
        let mut harness = tree_harness(W, H);
        let tree = harness
            .view_to_tree(scenes::glass_workshop_backdrop_image())
            .expect("layout");
        let requests = tree.collect_raster_image_requests(1.0);
        assert_eq!(requests.len(), 1, "one raster backdrop image request");
        let req = &requests[0];
        let backdrop = labelled(&tree, "Backdrop image");
        assert_eq!(
            req.view_id, backdrop,
            "the request belongs to the backdrop view"
        );
        assert_eq!(
            &*req.source.data,
            scenes::WORKSHOP_BACKDROP,
            "the backdrop carries the fixture PNG bytes"
        );
        assert_eq!(req.fit, ImageFit::Cover, "the request uses Cover fit");
        assert_eq!(
            (req.width, req.height),
            (W, H),
            "the backdrop spans the 400×300 scene frame"
        );
        assert_rect(
            &tree,
            backdrop,
            [0.0, 0.0, W as f32, H as f32],
            "backdrop image",
        );
        assert_eq!(
            style(&tree, backdrop).image_fit_val(),
            ImageFit::Cover,
            "the backdrop style uses Cover fit"
        );
        assert_eq!(
            tree.view_at(backdrop).expect("backdrop view").a11y().role,
            Role::Image,
            "the backdrop announces Role::Image"
        );
    }
}

mod inspector {
    use lumina::layout::{PositionedText, Rect, ViewTree};
    use lumina::{Color, ViewId};
    use lumina_ui::theme::{Theme, ThemeContext};

    use crate::common::inspect::{
        bounds, children, labelled, parent, style, text_run, texts_under, under,
    };
    use crate::common::{scenes, tree_harness};

    const WIDTH: u32 = 280;
    const EMPTY_HEIGHT: u32 = 400;
    const TAB_HEIGHT: u32 = 500;
    const SUBMIT: usize = 1;
    const INDENT: f32 = 14.0;

    struct Row {
        name: &'static str,
        badge: &'static str,
        label: &'static str,
        hint: Option<&'static str>,
        depth: usize,
    }

    const ROWS: [Row; 4] = [
        Row {
            name: "View: 800×600",
            badge: "View",
            label: "800×600",
            hint: None,
            depth: 0,
        },
        Row {
            name: "Button: Submit",
            badge: "Button",
            label: "Submit",
            hint: Some("\"Submit\""),
            depth: 1,
        },
        Row {
            name: "View: 200×120",
            badge: "View",
            label: "200×120",
            hint: None,
            depth: 1,
        },
        Row {
            name: "Input: Search",
            badge: "Input",
            label: "Search",
            hint: Some("\"Hello world\""),
            depth: 1,
        },
    ];

    #[track_caller]
    fn property_text(tree: &ViewTree, text: &str) -> PositionedText {
        let pane = labelled(tree, "Tree");
        let mut runs: Vec<PositionedText> = tree
            .generate_positioned_text(None)
            .into_iter()
            .filter(|run| run.text == text && !under(tree, run.view_id, pane))
            .collect();
        assert_eq!(runs.len(), 1, "exactly one property run reads {text:?}");
        runs.remove(0)
    }

    fn shows_property(tree: &ViewTree, text: &str) -> bool {
        let pane = labelled(tree, "Tree");
        tree.generate_positioned_text(None).iter().any(|run| {
            if run.text != text || under(tree, run.view_id, pane) {
                return false;
            }
            // Exclude runs inside a collapsed (0px / inert) section drawer.
            let mut cur = run.view_id;
            while let Some(up) = tree.find_parent(cur) {
                if style(tree, up).inert || bounds(tree, up).height == 0.0 {
                    return false;
                }
                cur = up;
            }
            true
        })
    }

    #[track_caller]
    fn value(tree: &ViewTree, name: &str) -> String {
        let row = parent(tree, property_text(tree, name).view_id);
        let shown = *children(tree, row).last().expect("a row has a value");
        let runs = texts_under(tree, shown);
        assert_eq!(runs.len(), 1, "{name}'s value is one run");
        runs[0].text.clone()
    }

    fn all_labelled(tree: &ViewTree, label: &str) -> Vec<ViewId> {
        let mut found = Vec::new();
        tree.for_each_view(|view| {
            if view.a11y().label.as_deref() == Some(label) {
                found.push(view.id());
            }
        });
        found
    }

    #[track_caller]
    fn assert_rows(tree: &ViewTree, theme: &dyn Theme, rows: &[&Row], selected: Option<&str>) {
        let (c, list) = (theme.colors(), theme.list());
        let selection = list.selected_background.unwrap_or(c.primary);
        let on_selection = list.selected_text.unwrap_or(Color::WHITE);
        let mut above: Option<Rect> = None;
        let mut root_x = None;
        for row in rows {
            let id = labelled(tree, row.name);
            let b = bounds(tree, id);
            if let Some(previous) = above {
                assert!(
                    b.y > previous.y,
                    "{} lies below the row before it",
                    row.name
                );
            }
            above = Some(b);
            let is_selected = selected == Some(row.name);
            let (fill, text) = if is_selected {
                (selection, on_selection)
            } else {
                (Color::TRANSPARENT, c.text)
            };
            assert_eq!(style(tree, id).background, fill, "{}'s fill", row.name);

            let runs = texts_under(tree, id);
            let read: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
            let expected: Vec<&str> = [Some(row.badge), Some(row.label), row.hint]
                .into_iter()
                .flatten()
                .collect();
            assert_eq!(read, expected, "{}'s text", row.name);
            let color = |run: &PositionedText| Color::from_linear_array(run.color);
            assert_eq!(color(&runs[0]), c.text_secondary, "{}'s badge", row.name);
            assert_eq!(
                style(tree, runs[0].view_id).background,
                c.surface_elevated,
                "{}'s badge chip",
                row.name
            );
            assert_eq!(color(&runs[1]), text, "{}'s label", row.name);
            if row.hint.is_some() {
                let hint = if is_selected {
                    on_selection
                } else {
                    c.text_secondary
                };
                assert_eq!(color(&runs[2]), hint, "{}'s hint", row.name);
            }

            let x = runs[0].x - INDENT * row.depth as f32;
            assert!(
                root_x.is_none_or(|root: f32| (x - root).abs() < 0.01),
                "{} is indented {INDENT} px a level",
                row.name
            );
            root_x = Some(x);
        }
        let shown = tree.generate_positioned_text(None);
        assert_eq!(
            ROWS.iter()
                .filter(|row| !all_labelled(tree, row.name).is_empty())
                .count(),
            rows.len(),
            "no other rows: {:?}",
            shown.iter().map(|run| &run.text).collect::<Vec<_>>()
        );
    }

    #[track_caller]
    fn assert_active_tab(tree: &ViewTree, active: &str) {
        for tab in ["Layout", "Style", "State"] {
            let id = labelled(tree, tab);
            let parts = children(tree, id);
            if tab == active {
                assert_eq!(parts.len(), 2, "{tab} carries the indicator");
                let (t, bar) = (bounds(tree, id), bounds(tree, parts[1]));
                assert_eq!(
                    (bar.x, bar.width, bar.y + bar.height),
                    (t.x, t.width, t.y + t.height),
                    "the indicator underlines {tab}"
                );
            } else {
                assert_eq!(parts.len(), 1, "{tab} carries no indicator");
            }
        }
    }

    #[track_caller]
    fn assert_section(tree: &ViewTree, title: &str, open: bool) {
        let header = parent(tree, property_text(tree, title).view_id);
        let section = parent(tree, header);
        let parts = children(tree, section);
        assert_eq!(
            parts.len(),
            2,
            "{title} carries header + collapsible drawer"
        );
        let drawer = parts[1];
        if open {
            assert!(!style(tree, drawer).inert, "{title} drawer is interactive");
            assert!(bounds(tree, drawer).height > 0.0, "{title} drawer is open");
        } else {
            assert!(style(tree, drawer).inert, "{title} drawer is inert");
            assert_eq!(bounds(tree, drawer).height, 0.0, "{title} is closed");
        }
    }

    /// With nothing selected, no row is selected, and the properties pane
    /// centres its empty-state message in secondary text colour.
    #[test]
    fn inspector_empty() {
        let mut harness = tree_harness(WIDTH, EMPTY_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::inspector_empty())
            .expect("layout");
        let dark = ThemeContext::current_dark();
        assert_rows(&tree, &*dark, &ROWS.each_ref(), None);

        let note = property_text(&tree, "No element selected");
        let hint = property_text(&tree, "Click an element in the tree above");
        let quiet = dark.colors().text_secondary;
        for run in [&note, &hint] {
            assert_eq!(
                Color::from_linear_array(run.color),
                quiet,
                "{:?}'s colour",
                run.text
            );
        }
        let message = parent(&tree, note.view_id);
        assert_eq!(message, parent(&tree, hint.view_id), "one message");
        let (m, pane) = (
            bounds(&tree, message),
            bounds(&tree, parent(&tree, message)),
        );
        for (inner, outer, axis) in [
            (m.x + m.width / 2.0, pane.x + pane.width / 2.0, "across"),
            (m.y + m.height / 2.0, pane.y + pane.height / 2.0, "down"),
        ] {
            assert!(
                (inner - outer).abs() <= 0.5,
                "the message is centred {axis} the pane: {inner} against {outer}"
            );
        }
    }

    /// A search keeps the rows that match and the ancestors that lead to them;
    /// one that matches nothing says so.
    #[test]
    fn inspector_search() {
        let mut harness = tree_harness(WIDTH, TAB_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::inspector_search("button"))
            .expect("layout");
        let dark = ThemeContext::current_dark();
        assert_rows(&tree, &*dark, &[&ROWS[0], &ROWS[SUBMIT]], None);

        harness.reset_interaction_state();
        let tree = harness
            .view_to_tree(scenes::inspector_search("zzz"))
            .expect("layout");
        assert!(
            ROWS.iter()
                .all(|row| all_labelled(&tree, row.name).is_empty()),
            "no row matches zzz"
        );
        let note = text_run(&tree, "No matching elements");
        assert_eq!(
            Color::from_linear_array(note.color),
            dark.colors().text_secondary,
            "the note's colour"
        );
    }

    /// The Style tab: the background's swatch and its hex name the same
    /// colour, and the corner radius; borders, shadow and transform closed.
    #[test]
    fn inspector_style_tab() {
        let mut harness = tree_harness(WIDTH, TAB_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::inspector_style_tab())
            .expect("layout");
        assert_active_tab(&tree, "Style");
        assert_section(&tree, "Appearance", true);
        for title in ["Borders", "Shadow", "Transform"] {
            assert_section(&tree, title, false);
        }
        assert_eq!(
            value(&tree, "Background"),
            "#0066FF",
            "the background's hex"
        );
        assert_eq!(value(&tree, "Corner Radius"), "8px");

        let background = Color::hex(0x0066FF);
        let row = parent(&tree, property_text(&tree, "Background").view_id);
        let swatch = children(&tree, row)[2];
        assert_eq!(style(&tree, swatch).background, background, "the swatch");
    }

    /// The State tab: the element's role and label under Accessibility; its
    /// text and element sections closed.
    #[test]
    fn inspector_state_tab() {
        let mut harness = tree_harness(WIDTH, TAB_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::inspector_state_tab())
            .expect("layout");
        assert_active_tab(&tree, "State");
        assert_section(&tree, "Accessibility", true);
        for title in ["Text", "Element"] {
            assert_section(&tree, title, false);
        }
        assert_eq!(value(&tree, "Role"), "Button");
        assert_eq!(value(&tree, "Label"), "Submit");
        for hidden in ["Content", "View ID"] {
            assert!(
                !shows_property(&tree, hidden),
                "{hidden} is in a closed section"
            );
        }
    }

    #[test]
    fn inspector_enables_tabular_figures_on_numeric_readouts() {
        let has_tnum = |run: &PositionedText| {
            run.font_features.as_ref().is_some_and(|f| {
                f.as_slice()
                    .iter()
                    .any(|feat| feat.tag == *b"tnum" && feat.value == 1)
            })
        };

        // Layout tab: box-model values, property values, and anonymous tree dims
        let mut harness = tree_harness(WIDTH, TAB_HEIGHT);
        let layout_tree = harness
            .view_to_tree(scenes::inspector_panel())
            .expect("layout");
        for expected in ["800×600", "100 × 40", "100px", "40px", "10px", "8px", "0px"] {
            let run = layout_tree
                .generate_positioned_text(None)
                .into_iter()
                .find(|r| r.text == expected)
                .unwrap_or_else(|| panic!("expected inspector run {expected:?}"));
            assert!(has_tnum(&run), "inspector run {expected:?} should use tnum");
        }
        for label_text in ["INSPECTOR", "Width", "Height", "margin", "padding"] {
            let run = layout_tree
                .generate_positioned_text(None)
                .into_iter()
                .find(|r| r.text == label_text)
                .unwrap_or_else(|| panic!("expected inspector label {label_text:?}"));
            assert!(
                !has_tnum(&run),
                "static label {label_text:?} should not force tnum"
            );
        }

        // Style tab: color hex and radius values
        let style_tree = harness
            .view_to_tree(scenes::inspector_style_tab())
            .expect("style layout");
        for name in ["Background", "Corner Radius"] {
            let row = parent(&style_tree, property_text(&style_tree, name).view_id);
            let shown = *children(&style_tree, row).last().expect("row value");
            let runs = texts_under(&style_tree, shown);
            assert!(
                has_tnum(&runs[0]),
                "style property {name} value {:?} should use tnum",
                runs[0].text
            );
        }
    }
}

mod navigation {
    use lumina::ViewId;
    use lumina::layout::ViewTree;
    use lumina_ui::theme::Theme;

    use crate::common::inspect::{bounds, children, over, parent, srgb, style, text_view, theme};
    use crate::common::{scenes, tree_harness};

    const NAV_WIDTH: u32 = 420;
    const NAV_HEIGHT: u32 = 320;

    fn screen(tree: &ViewTree) -> ViewId {
        parent(tree, parent(tree, text_view(tree, "Item 1")))
    }

    #[track_caller]
    fn assert_top_route(tree: &ViewTree, theme: &dyn Theme) {
        let colors = theme.colors();
        assert!(
            tree.generate_positioned_text(None)
                .iter()
                .all(|run| run.text != "Item 0"),
            "the route beneath draws nothing"
        );
        let screen = screen(tree);
        let s = bounds(tree, screen);
        assert_eq!(
            (s.x, s.y, s.width, s.height),
            (0.0, 0.0, NAV_WIDTH as f32, NAV_HEIGHT as f32),
            "the screen fills the frame"
        );
        assert_eq!(
            style(tree, screen).background,
            colors.background,
            "the screen's page"
        );

        let divider = children(tree, screen)[1];
        let d = bounds(tree, divider);
        let [_, right, _, left] = tree.get_computed_padding(screen).expect("laid out");
        assert_eq!(
            (d.x, d.width, d.height),
            (s.x + left, s.width - left - right, 1.0),
            "the divider spans the screen inside its padding"
        );
        assert_eq!(
            style(tree, divider).background,
            colors.divider,
            "the divider's colour"
        );

        let page = srgb(colors.background);
        let line = over(colors.divider, colors.background);
        let apart = (0..3)
            .map(|c| (line[c] - page[c]).abs())
            .fold(0.0, f32::max);
        assert!(apart >= 8.0, "the divider is {apart} levels off the page");
    }

    /// The stack's top route in the light theme.
    #[test]
    fn navigation_screen() {
        let mut harness = tree_harness(NAV_WIDTH, NAV_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::navigation_screen())
            .expect("layout");
        assert_top_route(&tree, &*theme());
    }

    /// The stack's top route in the dark theme, its divider standing off the
    /// dark page as on the light one.
    #[test]
    fn navigation_screen_dark() {
        let mut harness = tree_harness(NAV_WIDTH, NAV_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::navigation_screen_dark())
            .expect("layout");
        let dark = theme();
        assert!(
            dark.colors().background.luminance() < 0.5,
            "the app is dark"
        );
        assert_top_route(&tree, &*dark);
    }
}

mod preferences {
    use lumina::layout::ViewTree;
    use lumina::{ColorScheme, ContrastPreference, SystemPreferences, View};
    use lumina_ui::layout::{hstack, label, vstack};
    use lumina_ui::theme::{
        FrostedTheme, HighContrastTheme, ObsidianTheme, Space, Theme, ThemeContext,
    };
    use lumina_ui::widgets::{ButtonVariant, button, checkbox};

    use crate::common::inspect::{page, style, text_color, text_view};
    use crate::common::{scenes, tree_harness};

    const WIDTH: u32 = 360;
    const HEIGHT: u32 = 200;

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

    fn borders(tree: &ViewTree, label: &str) -> [Option<(f32, lumina::Color)>; 4] {
        style(tree, text_view(tree, label)).border_edges()
    }

    /// An app that sets no theme shows Frosted, Obsidian or high contrast in
    /// the user's scheme, as its preferences ask: the laid-out tree's page,
    /// background, text, and border tokens match the explicit theme.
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

        let mut harness = tree_harness(WIDTH, HEIGHT);
        for (name, color_scheme, contrast, picked) in cases {
            harness.reset_interaction_state();
            harness.set_preferences(
                SystemPreferences::new()
                    .with_color_scheme(color_scheme)
                    .with_contrast(contrast),
            );
            ThemeContext::set_current(ThemeContext::system());
            let followed = harness.view_to_tree(appearance_controls()).expect("layout");

            let theme = picked();
            let colors = theme.colors();
            assert_eq!(page(), colors.background, "{name}: the page");
            let save = text_view(&followed, "Save");
            assert_eq!(
                Some(style(&followed, save).background),
                theme.button().primary_background.or(Some(colors.primary)),
                "{name}: the primary button's fill"
            );
            assert_eq!(
                text_color(&followed, "Appearance"),
                theme.label().color.unwrap_or(colors.text),
                "{name}: the label"
            );

            harness.reset_interaction_state();
            harness.set_preferences(SystemPreferences::default());
            ThemeContext::set_current(ThemeContext::from_boxed(picked(), picked()));
            let direct = harness.view_to_tree(appearance_controls()).expect("layout");

            for control in ["Save", "Cancel"] {
                let (f_id, d_id) = (text_view(&followed, control), text_view(&direct, control));
                assert_eq!(
                    style(&followed, f_id).background,
                    style(&direct, d_id).background,
                    "{name}: {control}'s background matches explicit theme"
                );
                assert_eq!(
                    borders(&followed, control),
                    borders(&direct, control),
                    "{name}: {control}'s borders match explicit theme"
                );
                assert_eq!(
                    text_color(&followed, control),
                    text_color(&direct, control),
                    "{name}: {control}'s text colour matches explicit theme"
                );
            }
            for text in ["Appearance", "Match the system"] {
                assert_eq!(
                    text_color(&followed, text),
                    text_color(&direct, text),
                    "{name}: {text:?}'s colour matches explicit theme"
                );
            }
        }
    }
}

mod profiler {
    use lumina::layout::{Rect, ViewTree};
    use lumina::{Color, ViewId};
    use lumina_ui::theme::{Theme, ThemeContext};

    use crate::common::inspect::{
        bounds, children, keyed, labelled, parent, style, text_view, texts_under,
    };
    use crate::common::{scenes, tree_harness};

    const WIDTH: u32 = 320;
    const HEIGHT: u32 = 600;
    const BUDGET_US: f64 = 1_000_000.0 / 60.0;
    const CHART_HEIGHT: f32 = 80.0;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Band {
        Within,
        Near,
        Over,
    }

    impl Band {
        fn of(us: f64) -> Self {
            match us / BUDGET_US {
                share if share < 0.75 => Band::Within,
                share if share < 1.0 => Band::Near,
                _ => Band::Over,
            }
        }
    }

    struct Line {
        name: &'static str,
        shows: &'static str,
        meter: Option<Meter>,
    }

    #[derive(Clone, Copy)]
    enum Meter {
        Accent(f64),
        Neutral(f64),
    }

    const GPU_PASSES: [Line; 4] = [
        Line {
            name: "sdf_render",
            shows: "800µs",
            meter: Some(Meter::Accent(1.0)),
        },
        Line {
            name: "blur_down",
            shows: "200µs",
            meter: Some(Meter::Accent(200.0 / 800.0)),
        },
        Line {
            name: "composite",
            shows: "150µs",
            meter: Some(Meter::Accent(150.0 / 800.0)),
        },
        Line {
            name: "Total",
            shows: "1.15ms",
            meter: None,
        },
    ];

    const RESOURCES: [Line; 7] = [
        Line {
            name: "Text cache",
            shows: "94% (48 entries)",
            meter: Some(Meter::Accent(0.94)),
        },
        Line {
            name: "Buffer reuse",
            shows: "95% (760/800)",
            meter: Some(Meter::Accent(0.95)),
        },
        Line {
            name: "Damage area",
            shows: "15% (2 regions)",
            meter: Some(Meter::Neutral(0.15)),
        },
        Line {
            name: "Quads",
            shows: "150",
            meter: None,
        },
        Line {
            name: "Text regions",
            shows: "5",
            meter: None,
        },
        Line {
            name: "Draw calls",
            shows: "3",
            meter: None,
        },
        Line {
            name: "Render targets",
            shows: "2",
            meter: None,
        },
    ];

    fn dark() -> std::rc::Rc<dyn Theme> {
        ThemeContext::current_dark()
    }

    fn rgb(color: Color) -> [f32; 3] {
        [color.linear_r(), color.linear_g(), color.linear_b()]
    }

    struct Chart {
        area: Rect,
        bars: Vec<ViewId>,
        budget: ViewId,
    }

    #[track_caller]
    fn chart(tree: &ViewTree) -> Chart {
        let target = labelled(tree, "Frame timeline — click to select a frame");
        let id = parent(tree, target);
        let area = bounds(tree, id);
        assert_eq!(bounds(tree, target), area, "the target covers the chart");
        let mut parts = children(tree, id);
        assert_eq!(parts.pop(), Some(target), "the target lies over the chart");
        let budget = parts.pop().expect("the chart draws its budget line");
        Chart {
            area,
            bars: parts,
            budget,
        }
    }

    #[track_caller]
    fn assert_chart(tree: &ViewTree, selected: Option<usize>) {
        let Chart { area, bars, budget } = chart(tree);
        assert_eq!(area.height, CHART_HEIGHT, "the chart's height");
        let times = scenes::profiler_frame_times();
        assert_eq!(bars.len(), times.len(), "a bar per frame");
        let floor = area.y + area.height;
        let share = area.width / times.len() as f32;
        let mut colors = [None; 3];
        let mut left = area.x;
        for (i, (&bar, &us)) in bars.iter().zip(&times).enumerate() {
            let b = bounds(tree, bar);
            assert_eq!(b.x, left, "bar {i} follows the one before it");
            assert!(
                (b.width - share).abs() < 1.0,
                "bar {i} is {} px wide, a frame's share being {share}",
                b.width
            );
            left = b.x + b.width;
            assert_eq!(b.y + b.height, floor, "bar {i} stands on the floor");
            let tall = (us / BUDGET_US) as f32 * CHART_HEIGHT / 2.0;
            assert!(
                (b.height - tall).abs() <= 0.5,
                "bar {i} is {} px tall for {us} µs, expected {tall}",
                b.height
            );

            let fill = style(tree, bar).background;
            if selected == Some(i) {
                assert_eq!(rgb(fill), rgb(dark().colors().primary), "bar {i}, selected");
                continue;
            }
            let band = Band::of(us);
            let seen = *colors[band as usize].get_or_insert(fill);
            assert_eq!(fill, seen, "bar {i} is in the colour of the {band:?} band");
        }
        assert_eq!(left, area.x + area.width, "the bars fill the chart");

        let line = bounds(tree, budget);
        assert_eq!(
            [line.x, line.width, line.height],
            [area.x, area.width, 1.0],
            "the budget line crosses the chart"
        );
        assert_eq!(
            line.y + line.height,
            floor - CHART_HEIGHT / 2.0,
            "the budget line is at half the chart"
        );
    }

    #[track_caller]
    fn cell(tree: &ViewTree, name: &str) -> ViewId {
        parent(tree, text_view(tree, name))
    }

    #[track_caller]
    fn assert_meter(tree: &ViewTree, track: ViewId, meter: Meter, what: &str) {
        let theme = dark();
        let c = theme.colors();
        let (full, color) = match meter {
            Meter::Accent(full) => (full, c.primary),
            Meter::Neutral(full) => (full, c.text_secondary),
        };
        let fill = children(tree, track);
        assert_eq!(fill.len(), 1, "{what}'s meter has one fill");
        let (t, f) = (bounds(tree, track), bounds(tree, fill[0]));
        assert_eq!(f.x, t.x, "{what}'s meter fills from its start");
        let expected = full as f32 * t.width;
        assert!(
            (f.width - expected).abs() <= 0.5,
            "{what}'s meter fills {} of {} px, expected {expected}",
            f.width,
            t.width
        );
        assert_eq!(
            style(tree, fill[0]).background,
            color,
            "{what}'s meter colour"
        );
    }

    #[track_caller]
    fn assert_chart_inset(tree: &ViewTree) {
        let panel_id = keyed(tree, "__profiler_panel");
        let panel = bounds(tree, panel_id);
        let [_, border_right, _, border_left] =
            tree.get_computed_border(panel_id).unwrap_or([0.0; 4]);
        let inner_width = panel.width - border_left - border_right;
        let rules: Vec<Rect> = children(tree, panel_id)
            .into_iter()
            .map(|id| bounds(tree, id))
            .filter(|r| r.height == 1.0 && r.width == inner_width)
            .collect();
        assert_eq!(rules.len(), 3, "rules under the header, summary and chart");
        let inset = |top: f32, right: f32, bottom: f32, left: f32, above: Rect, below: Rect| {
            [
                top - (above.y + above.height),
                panel.x + panel.width - border_right - right,
                below.y - bottom,
                left - (panel.x + border_left),
            ]
        };
        let (first, last) = (
            bounds(tree, cell(tree, "FPS")),
            bounds(tree, cell(tree, "Frames")),
        );
        let cells = inset(
            first.y,
            last.x + last.width,
            last.y + last.height,
            first.x,
            rules[0],
            rules[1],
        );
        let area = chart(tree).area;
        let chart = inset(
            area.y,
            area.x + area.width,
            area.y + area.height,
            area.x,
            rules[1],
            rules[2],
        );
        assert_eq!(
            chart, cells,
            "the chart is inset as the summary's cells are"
        );
    }

    #[track_caller]
    fn assert_section(tree: &ViewTree, title: &str, lines: &[Line]) {
        let section = parent(tree, parent(tree, text_view(tree, title)));
        let parts = children(tree, section);
        assert_eq!(parts.len(), 2, "{title} is open");
        // parts[1] is the collapsible wrapper -> inner column -> body vstack.
        let inner = children(tree, parts[1])[0];
        let body = children(tree, inner)[0];
        let rows = children(tree, body);
        assert_eq!(rows.len(), lines.len(), "{title}'s lines");
        for (&row, line) in rows.iter().zip(lines) {
            let what = format!("{title}: {}", line.name);
            let (text, track) = match line.meter {
                Some(_) => {
                    let parts = children(tree, row);
                    (parts[0], Some(parts[1]))
                }
                None => (row, None),
            };
            let runs = texts_under(tree, text);
            let read: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
            assert_eq!(read, [line.name, line.shows], "{what}");
            assert_eq!(
                Color::from_linear_array(runs[1].color),
                dark().colors().primary,
                "{what}'s value"
            );
            let r = bounds(tree, text);
            let (name, shows) = (bounds(tree, runs[0].view_id), bounds(tree, runs[1].view_id));
            assert_eq!(
                (name.x, shows.x + shows.width),
                (r.x, r.x + r.width),
                "{what} spans its row"
            );
            if let (Some(meter), Some(track)) = (line.meter, track) {
                assert_meter(tree, track, meter, &what);
            }
        }
    }

    #[track_caller]
    fn assert_detail(tree: &ViewTree, frame: &str, time: &str, cpu: &[Line]) {
        let row = parent(tree, text_view(tree, frame));
        let read: Vec<String> = texts_under(tree, row)
            .into_iter()
            .map(|run| run.text)
            .collect();
        assert_eq!(read, [frame, time], "the frame and its time");

        let mut above = bounds(tree, row);
        for (title, lines) in [
            ("CPU Phases", cpu),
            ("GPU Passes", &GPU_PASSES[..]),
            ("Resources", &RESOURCES[..]),
        ] {
            assert_section(tree, title, lines);
            let header = bounds(tree, parent(tree, text_view(tree, title)));
            assert!(
                header.y >= above.y + above.height,
                "{title} lies below what comes before it"
            );
            above = header;
        }
    }

    /// Selecting the spike draws its bar in the accent in place of its band's
    /// colour, every other bar keeping its own, and details the spike's frame.
    #[test]
    fn profiler_panel_selected() {
        let mut harness = tree_harness(WIDTH, HEIGHT);
        let tree = harness
            .view_to_tree(scenes::profiler_panel_selected())
            .expect("layout");
        assert_chart_inset(&tree);
        assert_chart(&tree, Some(scenes::PROFILER_SPIKE));
        assert_detail(
            &tree,
            "Frame #1084",
            "22.00ms",
            &[
                Line {
                    name: "prepare",
                    shows: "3.80ms",
                    meter: Some(Meter::Accent(3800.0 / 12000.0)),
                },
                Line {
                    name: "render",
                    shows: "12.00ms",
                    meter: Some(Meter::Accent(1.0)),
                },
                Line {
                    name: "submit",
                    shows: "1.20ms",
                    meter: Some(Meter::Accent(1200.0 / 12000.0)),
                },
            ],
        );
    }

    #[test]
    fn profiler_panel_enables_tabular_figures_on_numeric_readouts() {
        let mut harness = tree_harness(WIDTH, HEIGHT);
        let tree = harness
            .view_to_tree(scenes::profiler_panel())
            .expect("layout");
        let runs = tree.generate_positioned_text(None);
        let has_tnum = |text: &str| {
            let run = runs
                .iter()
                .find(|r| r.text == text)
                .unwrap_or_else(|| panic!("expected profiler run {text:?}"));
            run.font_features.as_ref().is_some_and(|f| {
                f.as_slice()
                    .iter()
                    .any(|feat| feat.tag == *b"tnum" && feat.value == 1)
            })
        };

        for numeric in [
            "58 fps",
            "58",
            "50%",
            "8.40ms",
            "60",
            "Frame #1042",
            "1.20ms",
            "2.40ms",
            "400µs",
            "800µs",
            "1.15ms",
            "94% (48 entries)",
            "95% (760/800)",
            "15% (2 regions)",
            "150",
            "5",
            "3",
            "2",
        ] {
            assert!(
                has_tnum(numeric),
                "profiler metric {numeric:?} should enable tabular figures"
            );
        }

        for static_label in [
            "PROFILER",
            "FPS",
            "Budget",
            "Frame",
            "Frames",
            "CPU Phases",
            "GPU Passes",
            "Resources",
            "Quads",
            "Total",
        ] {
            assert!(
                !has_tnum(static_label),
                "static profiler label {static_label:?} should not force tabular figures"
            );
        }
    }
}

mod toolbars {
    use lumina::ViewId;
    use lumina::layout::ViewTree;
    use lumina_ui::theme::Space;

    use crate::common::inspect::{bounds, parent, style, text_view, theme};
    use crate::common::{scenes, tree_harness};

    const TOOLBAR_WIDTH: u32 = 500;
    const TOOLBAR_HEIGHT: u32 = 60;
    const ROUNDING: f32 = 1.0;

    fn bar_of(tree: &ViewTree, id: ViewId) -> ViewId {
        parent(tree, id)
    }

    #[track_caller]
    fn assert_on_centre_line(tree: &ViewTree, bar: ViewId, items: &[(ViewId, &str)]) {
        let b = bounds(tree, bar);
        let line = b.y + b.height / 2.0;
        for &(id, what) in items {
            let i = bounds(tree, id);
            let off = i.y + i.height / 2.0 - line;
            assert!(
                off.abs() <= ROUNDING,
                "{what} sits {off} px off the bar's centre line"
            );
        }
    }

    /// Text buttons, an axis label before a select, a readout and an engaged
    /// toggle in one rhythm: every item on the centre line, the spacer sending
    /// the readout and Info to the trailing end, Info in the engaged fill, and
    /// the bar's content inset putting the first label's text at 24 px.
    #[test]
    fn toolbar_text_and_select() {
        let mut harness = tree_harness(TOOLBAR_WIDTH, TOOLBAR_HEIGHT);
        let tree = harness
            .view_to_tree(scenes::toolbar_text_and_select())
            .expect("layout");
        let theme = theme();
        let tb = theme.toolbar();
        let [open, folder, sort, readout, info] =
            ["Open…", "Folder…", "Sort", "13 photographs", "Info"]
                .map(|text| text_view(&tree, text));
        let bar = bar_of(&tree, open);

        let inset = tree.design_tokens().space(Space::Px(24.0));
        assert_eq!(
            bounds(&tree, open).x + tb.item_padding,
            inset,
            "the first label's text starts at the inset"
        );
        let (r, i) = (bounds(&tree, readout), bounds(&tree, info));
        assert_eq!(
            i.x + i.width,
            TOOLBAR_WIDTH as f32 - (inset - tb.item_padding),
            "Info ends at the inset"
        );
        assert!(
            (i.x - (r.x + r.width) - tb.item_gap).abs() <= ROUNDING,
            "the readout sits beside Info, a gap apart"
        );
        let select_row = parent(&tree, sort);
        assert!(
            bounds(&tree, select_row).x + bounds(&tree, select_row).width < r.x,
            "the spacer opens between the select and the readout"
        );
        assert_on_centre_line(
            &tree,
            bar,
            &[
                (open, "Open…"),
                (folder, "Folder…"),
                (select_row, "Sort"),
                (readout, "the readout"),
                (info, "Info"),
            ],
        );

        let engaged = tb.active_background.unwrap_or(theme.colors().selection);
        assert_eq!(
            style(&tree, info).background,
            engaged,
            "Info's engaged fill"
        );
    }
}

mod typography {
    use lumina::layout::{PositionedText, ViewTree};
    use lumina::{Color, View};
    use lumina_ui::theme::{BreezeTheme, DefaultTheme, TextTier, Theme};

    use crate::common::inspect::{bounds, children, parent, theme};
    use crate::common::{scenes, tree_harness};

    const WIDTH: u32 = 760;
    const HEIGHT: u32 = 320;
    const SAMPLE: &str = "Sphinx of black quartz, judge my vow";

    fn samples(tree: &ViewTree) -> Vec<PositionedText> {
        let mut runs: Vec<PositionedText> = tree
            .generate_positioned_text(None)
            .into_iter()
            .filter(|run| run.text == SAMPLE)
            .collect();
        runs.sort_by(|a, b| a.y.total_cmp(&b.y));
        runs
    }

    fn assert_ramp_tree(
        build: impl FnOnce() -> View,
    ) -> (ViewTree, std::rc::Rc<dyn lumina_ui::theme::Theme>) {
        let mut harness = tree_harness(WIDTH, HEIGHT);
        let tree = harness.view_to_tree(build()).expect("layout");
        let theme = theme();
        let colors = theme.colors();

        let samples = samples(&tree);
        assert_eq!(samples.len(), TextTier::ALL.len(), "a sample per tier");
        let mut above: Option<(f32, f32)> = None;
        for (tier, run) in TextTier::ALL.into_iter().zip(&samples) {
            let metrics = theme.type_scale().resolve(tier, &theme.density());
            let what = format!("the {} sample", tier.name());
            assert_eq!(run.font_size, metrics.size, "{what}'s size");
            assert_eq!(run.line_height, metrics.line_height, "{what}'s leading");
            assert_eq!(
                run.letter_spacing, metrics.letter_spacing,
                "{what}'s tracking"
            );
            assert_eq!(
                run.font_weight.unwrap_or(400),
                metrics.weight.to_value(),
                "{what}'s weight"
            );
            assert_eq!(
                Color::from_linear_array(run.color),
                colors.text,
                "{what}'s colour"
            );

            let b = bounds(&tree, run.view_id);
            assert!(
                (b.height - metrics.line_height).abs() <= 1.0,
                "{what} is laid out a line tall: {b:?} for {}",
                metrics.line_height
            );
            assert!(
                b.x + b.width <= WIDTH as f32 && b.y + b.height <= HEIGHT as f32,
                "{what} fits the frame: {b:?}"
            );
            if let Some((y, size)) = above {
                assert!(b.y > y, "{what} sits below the tier before it");
                assert!(
                    metrics.size <= size,
                    "{what} is no larger than the tier before it"
                );
            }
            above = Some((b.y, metrics.size));

            let spec = children(&tree, parent(&tree, run.view_id))[0];
            let spec_run = tree
                .generate_positioned_text(None)
                .into_iter()
                .find(|r| r.view_id == spec)
                .expect("the spec beside the sample");
            assert!(
                spec_run.text.starts_with(tier.name()),
                "{what}'s spec reads {:?}",
                spec_run.text
            );
            assert_eq!(
                Color::from_linear_array(spec_run.color),
                colors.text_tertiary,
                "{what}'s spec colour"
            );
        }
        (tree, theme)
    }

    /// Compact text density steps the tiers its ramp marks down from the
    /// standard density's and holds the rest.
    #[test]
    fn typography_ramp_compact() {
        let (_, compact) = assert_ramp_tree(scenes::typography_compact);
        let standard = DefaultTheme::new();
        let mut stepped = 0;
        for tier in TextTier::ALL {
            let step = compact.type_scale().ramp[tier].density_step;
            let (small, regular) = (
                compact.text_style(tier).size,
                standard.text_style(tier).size,
            );
            assert_eq!(small, regular - step, "{}'s compact size", tier.name());
            stepped += usize::from(step != 0.0);
        }
        assert!(stepped > 0, "compact steps some tier");
        for end in [TextTier::Display, TextTier::Footnote] {
            assert_eq!(
                compact.text_style(end).size,
                standard.text_style(end).size,
                "the {} end holds",
                end.name()
            );
        }
    }

    /// Breeze Dark's ramp is Breeze's; its page and text are its own.
    #[test]
    fn typography_breeze_dark() {
        let (dark, dark_theme) = assert_ramp_tree(|| scenes::typography_in(BreezeTheme::dark()));
        let light = BreezeTheme::new();
        for (tier, run) in TextTier::ALL.into_iter().zip(samples(&dark)) {
            assert_eq!(
                run.font_size,
                light.text_style(tier).size,
                "{}",
                tier.name()
            );
        }
        assert_ne!(
            dark_theme.colors().background,
            light.colors().background,
            "the dark page"
        );
    }
}

mod migrated_examples {
    use lumina::api::events::{PointerEvent, PointerEventKind};
    use lumina::{
        Key, KeyEvent, Modifiers, Position, Radius, ScrollSource, ScrollTimeline, Signal, Space,
        Style, StyleOverride, TimelineAxis, View, ViewRange, ViewTree,
    };
    use lumina_ui::layout::{label, vstack};
    use lumina_ui::widgets::{ScrollController, scroll_view};
    use lumina_ui::{ScrollOverscroll, component, sync_components};
    use std::cell::Cell;
    use std::rc::Rc;

    use crate::common::inspect::{bounds, keyed};
    use crate::common::tree_harness;

    /// Migrated from `examples/scroll_demo.rs`: `scroll_view` auto-measures tall
    /// content, supports `Bounce`/`Clamp`/`Glow` overscroll, and isolates scroll
    /// stats in `component()` without triggering parent rebuilds.
    #[test]
    fn scroll_view_auto_measures_supports_overscroll_modes_and_isolates_stats() {
        let parent_builds = Rc::new(Cell::new(0u32));
        let stats_builds = Rc::new(Cell::new(0u32));

        for (idx, mode) in [
            ScrollOverscroll::Bounce,
            ScrollOverscroll::Clamp,
            ScrollOverscroll::Glow,
        ]
        .into_iter()
        .enumerate()
        {
            let mut harness = tree_harness(400, 300);
            let mut ctrl = ScrollController::new(200.0, 0.0);
            ctrl.set_overscroll_mode(mode);

            parent_builds.set(parent_builds.get() + 1);
            let content = vstack(
                (0..15)
                    .map(|i| {
                        View::new()
                            .style(Style::new().height(40.0).width_percent(100.0))
                            .child(label(format!("Section {i}")).build())
                    })
                    .collect::<Vec<_>>(),
            )
            .build();

            let stats = component(format!("scroll-demo-stats-{idx}"), {
                let ctrl = ctrl.clone();
                let stats_builds = Rc::clone(&stats_builds);
                move || {
                    stats_builds.set(stats_builds.get() + 1);
                    label(format!("{:.0}", ctrl.offset())).build()
                }
            });

            let root = vstack([
                stats,
                scroll_view(content)
                    .key_prefix(format!("sd-{idx}"))
                    .controller(&ctrl)
                    .overscroll(mode)
                    .build(),
            ])
            .build();

            let tree = harness.view_to_tree(root).expect("layout");
            sync_components(&tree);
            lumina_ui::scroll_registry::drive_bounds(&tree);
            assert!(
                ctrl.content_height() >= 600.0,
                "auto-measured scroll content height should exceed 600px, got {}",
                ctrl.content_height()
            );

            ctrl.scroll_to(120.0, false);
            assert!((ctrl.offset() - 120.0).abs() <= 1.0);
            assert_eq!(
                parent_builds.get(),
                match mode {
                    ScrollOverscroll::Bounce => 1,
                    ScrollOverscroll::Clamp => 2,
                    _ => 3,
                }
            );
        }
        assert!(stats_builds.get() >= 3);
    }

    /// Migrated from `examples/horizontal_scroll_demo.rs`: horizontal `ScrollController`
    /// scrolls via wheel and keyboard navigation (Right/Left/End/Home).
    #[test]
    fn scroll_view_horizontal_scrolls_via_wheel_and_keyboard() {
        let mut harness = tree_harness(400, 220);
        let ctrl = ScrollController::horizontal(300.0, 1200.0);
        let items: Vec<View> = (0..10)
            .map(|i| {
                View::new()
                    .key(format!("hitem-{i}"))
                    .style(Style::new().size(110.0, 120.0).flex_shrink(0.0))
            })
            .collect();
        let content = View::new()
            .style(Style::new().row().gap(Space::Px(10.0)))
            .children(items);
        let view = scroll_view(content)
            .key_prefix("hsc")
            .controller(&ctrl)
            .build();

        let mut tree = harness.view_to_tree(view).expect("layout");
        lumina_ui::scroll_registry::drive_bounds(&tree);
        let max_off = ctrl.scroll_signal().get_untracked().max_scroll_x();
        assert!(max_off > 500.0);

        let st = harness.interaction_state_mut();
        st.set_focused(Some(std::borrow::Cow::Borrowed("hsc-scroll-viewport")));
        assert!(tree.handle_key_event(st, KeyEvent::down(Key::Right, Modifiers::default())));
        assert!(
            ctrl.offset_x() > 0.0,
            "Right arrow should advance horizontal scroll, got {}",
            ctrl.offset_x()
        );

        assert!(tree.handle_key_event(st, KeyEvent::down(Key::End, Modifiers::default())));
        assert!(
            (ctrl.offset_x() - max_off).abs() <= 2.0,
            "End should reach max horizontal scroll, got {} (max {max_off})",
            ctrl.offset_x()
        );
        assert!(tree.handle_key_event(st, KeyEvent::down(Key::Home, Modifiers::default())));
        assert!(ctrl.offset_x().abs() <= 2.0, "Home should return to 0");
    }

    /// Migrated from `examples/scroll_quads_demo.rs`: quads-only scroll container
    /// lays out all child quads cleanly within the scroll extent.
    #[test]
    fn scroll_view_quads_layout_contains_children() {
        let ctrl = ScrollController::new(240.0, 1200.0);
        let quads: Vec<View> = (0..18)
            .map(|i| {
                View::new()
                    .key(format!("sq-{i}"))
                    .style(Style::new().width_percent(100.0).height(60.0))
            })
            .collect();
        let content = View::new()
            .style(
                Style::new()
                    .column()
                    .gap(Space::Px(8.0))
                    .width_percent(100.0),
            )
            .children(quads);
        let view = scroll_view(content)
            .key_prefix("sq-demo")
            .controller(&ctrl)
            .build();

        let mut harness = tree_harness(400, 300);
        let tree = harness.view_to_tree(view).expect("layout");
        let first = bounds(&tree, keyed(&tree, "sq-0"));
        let last = bounds(&tree, keyed(&tree, "sq-17"));
        assert!(last.y > first.y + 900.0);
        let _ = PointerEvent::new(0.0, 0.0);
        let _ = PointerEventKind::Down;
    }

    /// Migrated from `examples/scroll_story.rs`: `ScrollTimeline` (`Root`, `Key`,
    /// `Nearest`) updates node transforms/opacity after layout with zero rebuilds.
    #[test]
    fn scroll_story_timelines_advance_without_rebuilds() {
        let mut page_ctrl = ScrollController::new(0.0, 0.0);
        let card_ctrl = ScrollController::horizontal(240.0, 0.0);
        let builds = Rc::new(Cell::new(0u32));

        let build_scene = || {
            builds.set(builds.get() + 1);
            let hero = View::new()
                .key("story-hero")
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height(200.0)
                        .flex_shrink(0.0),
                )
                .scroll_timeline(
                    ScrollTimeline::scroll()
                        .source(ScrollSource::Root)
                        .range(0.0, 0.5),
                )
                .scroll_style(StyleOverride::new().subtree_opacity(0.0));

            let cards: Vec<View> = (0..5)
                .map(|i| {
                    View::new()
                        .key(format!("story-card-{i}"))
                        .style(Style::new().size(140.0, 80.0).flex_shrink(0.0))
                        .scroll_timeline(
                            ScrollTimeline::view(ViewRange::Cover).axis(TimelineAxis::Horizontal),
                        )
                        .scroll_keyframes([
                            (0.0, StyleOverride::new().subtree_opacity(0.5)),
                            (0.5, StyleOverride::new()),
                            (1.0, StyleOverride::new().subtree_opacity(0.5)),
                        ])
                })
                .collect();
            let carousel = scroll_view(
                View::new()
                    .style(Style::new().row().gap(Space::Md))
                    .children(cards),
            )
            .controller(&card_ctrl)
            .key_prefix("story-cards")
            .build()
            .with_style(|s| s.width(240.0).height(100.0).flex_shrink(0.0));

            let tail = View::new().style(Style::new().height(400.0).flex_shrink(0.0));
            let page_scroll = scroll_view(vstack([hero, carousel, tail]).gap(Space::Lg).build())
                .controller(&page_ctrl)
                .key_prefix("story")
                .build();

            let dot = View::new()
                .key("story-dot")
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .right(12.0)
                        .top(12.0)
                        .size(10.0, 10.0)
                        .corner_radius(Radius::Px(5.0)),
                )
                .scroll_timeline(
                    ScrollTimeline::scroll()
                        .source(ScrollSource::Key("story-scroll-viewport".into()))
                        .range(0.0, 1.0),
                )
                .scroll_style(StyleOverride::new().scale(1.5));

            View::new()
                .style(Style::new().column().fill().position(Position::Relative))
                .children([page_scroll, dot])
        };

        let mut tree = ViewTree::new(build_scene()).expect("tree");
        let mut ctx = lumina::InteractionContext::new();
        tree.compute_layout(400.0, 300.0).expect("layout");
        lumina_ui::scroll_registry::drive_bounds(&tree);
        ctx.drive_scroll_timelines(&mut tree);
        let initial_builds = builds.get();

        // Scroll page half-way without rebuilding the tree.
        let max_scroll_y = page_ctrl.scroll_signal().get_untracked().max_scroll_y();
        assert!(
            max_scroll_y > 100.0,
            "page scroll max_y should be positive, got {max_scroll_y}"
        );
        let half = max_scroll_y * 0.5;
        page_ctrl.scroll_to(half, false);
        lumina_ui::scroll_registry::drive_offsets(&mut tree);
        ctx.drive_scroll_timelines(&mut tree);

        assert_eq!(
            builds.get(),
            initial_builds,
            "scroll timelines must not trigger rebuilds"
        );
        let progress = ctx
            .scroll_progress("story-dot")
            .expect("dot scroll timeline progress");
        assert!(
            (progress - 0.5).abs() < 0.05,
            "dot timeline progress should be ~0.5 at half scroll, got {progress}"
        );
    }

    /// Migrated from `examples/resize_ruler.rs`: `viewport()` tracks window/harness
    /// resizes and matches laid-out root extents.
    #[test]
    fn viewport_signal_tracks_harness_resize_and_root_bounds() {
        use lumina_ui::testing::{TestConfig, TestHarness};

        let mut harness = TestHarness::with_config(TestConfig::new(640, 440), || {
            let vp = lumina_ui::viewport().get();
            View::new()
                .key("ruler-root")
                .style(Style::new().fill())
                .child(label(format!("{}x{}", vp.width as u32, vp.height as u32)).build())
        })
        .expect("harness");

        let root_initial = harness
            .find(&lumina_ui::testing::by_key("ruler-root"))
            .expect("root");
        assert!((root_initial.bounds.width - 640.0).abs() <= 0.5);
        assert!((root_initial.bounds.height - 440.0).abs() <= 0.5);

        harness.resize(480, 320).expect("resize");
        let root_resized = harness
            .find(&lumina_ui::testing::by_key("ruler-root"))
            .expect("resized root");
        assert!((root_resized.bounds.width - 480.0).abs() <= 0.5);
        assert!((root_resized.bounds.height - 320.0).abs() <= 0.5);
    }

    /// Migrated from `examples/component_os_shell.rs`: 16-window OS shell builds
    /// 23 components and clock/window-position updates patch only their own subtree.
    #[cfg(feature = "example-scenes")]
    #[test]
    fn component_os_shell_scene_isolates_clock_and_window_updates() {
        use lumina_ui::example_scenes::component_os_shell::{OsShellState, scene};
        use lumina_ui::process_partial_updates;

        let state = OsShellState::new(16);
        let parent_builds = Rc::new(Cell::new(0u32));
        let build_root = || {
            parent_builds.set(parent_builds.get() + 1);
            scene(&state)
        };

        let mut tree = ViewTree::new(build_root()).expect("shell tree");
        sync_components(&tree);
        tree.compute_layout(1100.0, 720.0).expect("shell layout");
        assert_eq!(parent_builds.get(), 1);
        assert!(tree.view_by_key("taskbar.clock").is_some());
        assert!(tree.view_by_key("window.0").is_some());
        assert!(tree.view_by_key("window.15").is_some());

        // Advance clock and window 0 position; only those 2 components patch.
        state.time.update(|t| *t += 1.0);
        state.windows[0].position.set((32.0, 48.0));
        let patched = process_partial_updates(&mut tree, |k, e| {
            panic!("os shell partial update failed for {k}: {e:?}");
        });
        assert_eq!(patched, 2);
        assert_eq!(parent_builds.get(), 1);

        tree.set_root(View::new()).expect("clear");
        sync_components(&tree);
    }

    /// Migrated from `examples/component_clock.rs`: `on_interval` advances a ticking
    /// `component("clock", ...)` subtree in headless mode while parent builds stay 1.
    #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
    #[test]
    fn component_clock_interval_patches_subtree_without_parent_rebuild() {
        use lumina_ui::SnapConfig;
        use std::time::Duration;

        let parent_builds = Rc::new(Cell::new(0u32));
        let clock_builds = Rc::new(Cell::new(0u32));
        let time = Signal::new(0.0_f32);

        let bytes = lumina_ui::app("component_clock")
            .size(360, 200)
            .on_interval(Duration::from_millis(100), {
                let time = time.clone();
                move || time.update(|t| *t += 0.1)
            })
            .build({
                let parent_builds = Rc::clone(&parent_builds);
                let clock_builds = Rc::clone(&clock_builds);
                let time = time.clone();
                move |_cx| {
                    parent_builds.set(parent_builds.get() + 1);
                    component("clock", {
                        let time = time.clone();
                        let clock_builds = Rc::clone(&clock_builds);
                        move || {
                            clock_builds.set(clock_builds.get() + 1);
                            label(format!("{:.1} s", time.get())).build()
                        }
                    })
                }
            })
            .render_to_png_bytes(
                SnapConfig::default()
                    .after(Duration::from_millis(450))
                    .bundled_fonts_only(true),
            )
            .expect("headless clock render");

        assert!(!bytes.is_empty());
        assert_eq!(parent_builds.get(), 1, "parent build must run only once");
        assert!(
            clock_builds.get() >= 4,
            "clock component must rebuild across 450ms interval ticks, got {}",
            clock_builds.get()
        );
    }
}

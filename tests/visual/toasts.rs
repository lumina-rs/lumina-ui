//! Toasts: the card in each variant, with an action, dismissible and dark,
//! and a `ToastHost` stack entering and losing its middle toast.
//!
//! A card is a row inside the theme's toast metrics: an accent bar in its
//! variant's colour, the message, then an optional action and close button.
//! The laid-out tree states all of it, and the frame confirms the accent bars
//! drew in their tokens.
//!
//! A host's motion is lumina's presence primitive. What this crate wires is
//! the stack (its keys, order, anchoring and spring) and the frozen exit
//! ghost surviving the overlay resolver's rebuild of the stack every frame,
//! so the stack's transforms are read off its overlay tree and the frames
//! are checked against them.

use lumina::layout::{Rect, ViewTree};
use lumina::math::spring_step;
use lumina::testing::{Fuzz, capture, compare_renders};
use lumina::{Color, Space, Transition, View, ViewId};
use lumina_ui::overlay::ToastLayerExt;
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{ToastHost, ToastId, ToastVariant, toast};

use crate::common::inspect::{
    assert_reads, bounds, children, keyed, labelled, page, srgb, style, text_color, text_run,
    text_view, theme,
};
use crate::common::{WidgetTestHarness, harness, pixel, scenes};

const TOAST_WIDTH: u32 = 500;
const TOAST_HEIGHT: u32 = 300;
const ACTION_HEIGHT: u32 = 200;

/// The variants scene's cards, top to bottom.
const VARIANTS: [(&str, ToastVariant); 4] = [
    ("Information message", ToastVariant::Info),
    ("File saved successfully", ToastVariant::Success),
    ("Disk space running low", ToastVariant::Warning),
    ("Upload failed", ToastVariant::Error),
];

/// The dismissible scene's wrapping message.
const LONG: &str = "Connection lost — changes are not being saved";

/// The colour `variant` accents its card with in `theme`.
fn accent(theme: &dyn Theme, variant: ToastVariant) -> Color {
    let colors = theme.colors();
    match variant {
        ToastVariant::Info => colors.primary,
        ToastVariant::Success => colors.success,
        ToastVariant::Warning => colors.warning,
        ToastVariant::Error => colors.error,
    }
}

/// The fill of a `variant` card in `theme`: the theme's background for the
/// variant, or its card background tinted toward the accent.
fn tint(theme: &dyn Theme, variant: ToastVariant) -> Color {
    let (colors, t) = (theme.colors(), theme.toast());
    let base = t.background.unwrap_or(colors.surface_elevated);
    let (set, amount) = match variant {
        ToastVariant::Info => (t.info_background, 0.08),
        ToastVariant::Success => (t.success_background, 0.08),
        ToastVariant::Warning => (t.warning_background, 0.10),
        ToastVariant::Error => (t.error_background, 0.08),
    };
    set.unwrap_or_else(|| base.lerp(accent(theme, variant), amount))
}

/// The bottom edge of `r`.
fn bottom(r: Rect) -> f32 {
    r.y + r.height
}

/// The right edge of `r`.
fn right(r: Rect) -> f32 {
    r.x + r.width
}

/// Whether `inner` lies inside `outer`.
fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && right(inner) <= right(outer)
        && bottom(inner) <= bottom(outer)
}

/// The vertical centre of `r`.
fn middle(r: Rect) -> f32 {
    r.y + r.height / 2.0
}

/// The toast card announcing `message`: its accent bar first, its message
/// next.
#[track_caller]
fn toast_card(tree: &ViewTree, message: &str) -> (ViewId, Vec<ViewId>) {
    let card = labelled(tree, message);
    let parts = children(tree, card);
    assert_eq!(
        parts[1],
        text_view(tree, message),
        "the message follows the bar"
    );
    (card, parts)
}

/// The box `message`'s lines fill, and how many lines it was laid out on.
#[track_caller]
fn text_block(tree: &ViewTree, message: &str) -> (Rect, f32) {
    let run = text_run(tree, message);
    let lines = (run.height / run.line_height).round();
    (Rect::new(run.x, run.y, run.width, run.height), lines)
}

/// Asserts `message`'s text block is centred between its card's top and
/// bottom, so a wrapped message sits no lower than a short one.
#[track_caller]
fn assert_centred(tree: &ViewTree, card: ViewId, message: &str) {
    let (c, (t, _)) = (bounds(tree, card), text_block(tree, message));
    let (above, below) = (t.y - c.y, bottom(c) - bottom(t));
    assert!(
        (above - below).abs() <= 0.5,
        "{message} sits {above} below its card's top and {below} above its bottom"
    );
}

/// Asserts the accent bar `bar` draws its `color` at its centre.
#[track_caller]
fn assert_bar_reads(pixels: &[u8], width: u32, bar: Rect, color: Color, what: &str) {
    let (x, y) = ((bar.x + bar.width / 2.0) as u32, middle(bar) as u32);
    assert_reads(pixel(pixels, width, x, y), srgb(color), 1.0, what);
}

/// Every variant's card is the theme's toast: the same width, the theme's
/// gap apart, its message centred, its accent bar and fill in the variant's
/// colours.
#[test]
fn toast_variants() {
    let mut harness = harness(TOAST_WIDTH, TOAST_HEIGHT);
    let scene = harness
        .render("toast_variants", scenes::toast_variants())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let gap = tree.design_tokens().space(Space::Md);
    let mut above: Option<Rect> = None;
    for (message, variant) in VARIANTS {
        let (card, parts) = toast_card(tree, message);
        let c = bounds(tree, card);
        assert_eq!(c.width, theme.toast().max_width, "{message}'s width");
        if let Some(previous) = above {
            assert_eq!(c.y - bottom(previous), gap, "the gap above {message}");
        }
        above = Some(c);
        assert_eq!(
            style(tree, card).background,
            tint(&*theme, variant),
            "{message}'s fill"
        );
        let color = accent(&*theme, variant);
        assert_eq!(
            style(tree, parts[0]).background,
            color,
            "{message}'s accent bar"
        );
        assert_centred(tree, card, message);
        assert_bar_reads(
            &scene.pixels,
            TOAST_WIDTH,
            bounds(tree, parts[0]),
            color,
            &format!("{message}'s accent bar"),
        );
    }
}

/// An action takes the variant's accent and ends the card at its padding,
/// after a left-aligned message; with no `.dismissible`, no close button
/// follows it.
#[test]
fn toast_with_action() {
    let mut harness = harness(TOAST_WIDTH, ACTION_HEIGHT);
    let scene = harness
        .render("toast_with_action", scenes::toast_with_action())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (card, parts) = toast_card(tree, "Item deleted");
    let action = text_view(tree, "Undo");
    assert_eq!(
        parts,
        [parts[0], text_view(tree, "Item deleted"), action],
        "bar, message and action, and no close button"
    );
    assert_eq!(
        text_color(tree, "Undo"),
        accent(&*theme, ToastVariant::Success),
        "the action's colour"
    );
    assert_eq!(
        right(bounds(tree, action)),
        right(bounds(tree, card)) - theme.toast().padding_horizontal,
        "the action ends at the card's padding"
    );
    assert_eq!(
        bounds(tree, parts[1]).x,
        right(bounds(tree, parts[0])) + 12.0,
        "the message starts a gap after the bar"
    );
    assert_centred(tree, card, "Item deleted");
}

/// Asserts the dismissible scene's cards: the long message wraps onto two
/// lines inside its card and the short one keeps one, each centred, with
/// the close button inside the card and centred on the message.
#[track_caller]
fn assert_dismissible(tree: &ViewTree) {
    for (message, lines) in [(LONG, 2.0), ("Item deleted", 1.0)] {
        let (card, parts) = toast_card(tree, message);
        let c = bounds(tree, card);
        let (block, laid) = text_block(tree, message);
        assert_eq!(laid, lines, "{message}'s lines");
        assert!(inside(block, c), "{message} lies inside its card");
        assert_centred(tree, card, message);
        let close = *parts.last().expect("a card has parts");
        assert!(
            inside(bounds(tree, close), c),
            "{message}'s close button lies inside its card"
        );
        // Both boxes are laid out on whole pixels, so centring the close
        // button in the message's height can round it half a pixel low.
        let (glyph, words) = (
            bounds(tree, children(tree, close)[0]),
            bounds(tree, parts[1]),
        );
        assert!(
            (middle(glyph) - middle(words)).abs() <= 0.5,
            "{message}'s close glyph {glyph:?} is centred on its message {words:?}"
        );
    }
}

/// Dismissible cards, one wrapping: see [`assert_dismissible`].
#[test]
fn toast_dismissible() {
    let mut harness = harness(TOAST_WIDTH, TOAST_HEIGHT);
    let scene = harness
        .render("toast_dismissible", scenes::toast_dismissible(false))
        .expect("render");
    assert_dismissible(&scene.tree);
}

/// `.dark()` cards on the dark page: laid out exactly as the light ones,
/// in the dark theme's fills and text.
#[test]
fn toast_dismissible_dark() {
    let mut harness = harness(TOAST_WIDTH, TOAST_HEIGHT);
    let scene = harness
        .render("toast_dismissible_dark", scenes::toast_dismissible(true))
        .expect("render");
    let tree = &scene.tree;
    assert_dismissible(tree);
    let light = harness
        .view_to_tree(scenes::toast_dismissible(false))
        .expect("light scene");

    let dark = ThemeContext::current_dark();
    let t = dark.toast();
    let text = t.text_color.unwrap_or(dark.colors().text);
    for (message, variant) in [
        (LONG, ToastVariant::Error),
        ("Item deleted", ToastVariant::Info),
    ] {
        let (card, parts) = toast_card(tree, message);
        let (light_card, light_parts) = toast_card(&light, message);
        assert_eq!(
            bounds(tree, card),
            bounds(&light, light_card),
            "{message}'s card"
        );
        for (part, light_part) in parts.iter().zip(&light_parts) {
            assert_eq!(
                bounds(tree, *part),
                bounds(&light, *light_part),
                "{message}'s parts"
            );
        }
        assert_eq!(
            style(tree, card).background,
            tint(&*dark, variant),
            "{message}'s fill"
        );
        assert_eq!(text_color(tree, message), text, "{message}'s text");
    }
    assert_eq!(
        text_color(tree, "Undo"),
        accent(&*dark, ToastVariant::Info),
        "the action's colour"
    );
    assert!(page().luminance() > 0.5, "the app is light");
    assert_reads(
        scene.pixel(0, 0),
        srgb(dark.colors().background),
        0.5,
        "the dark page",
    );
}

const HOST_WIDTH: u32 = 420;
const HOST_HEIGHT: u32 = 320;

/// 20 frames a second, so the enter's first frames fall mid-flight.
const DT: f32 = 1.0 / 20.0;

/// How far a card slides in from, and out to, its edge.
const SLIDE: f32 = 24.0;

/// The three toasts a host shows, top to bottom, with their variants.
const SHOWN: [(&str, ToastVariant); 3] = [
    ("File saved", ToastVariant::Success),
    ("Item deleted", ToastVariant::Info),
    ("Connection lost", ToastVariant::Error),
];

/// A `ToastHost` attached at the root of an app, drawn frame by frame as
/// the runner draws it.
struct Host {
    harness: WidgetTestHarness,
    tree: ViewTree,
    host: ToastHost,
}

impl Host {
    fn new() -> Self {
        let mut harness = harness(HOST_WIDTH, HOST_HEIGHT);
        let host = ToastHost::new();
        let tree = harness
            .view_to_tree(View::new().toasts(&host))
            .expect("tree");
        Self {
            harness,
            tree,
            host,
        }
    }

    /// Shows `toasts`, staying until dismissed; Item deleted offers
    /// `action`.
    fn show(&self, toasts: &[(&str, ToastVariant)], action: &str) -> Vec<ToastId> {
        toasts
            .iter()
            .map(|&(message, variant)| {
                let mut card = toast(message).variant(variant);
                if message == "Item deleted" {
                    card = card.action(action);
                }
                self.host.show(card, std::time::Duration::ZERO)
            })
            .collect()
    }

    /// Where the cards announcing `messages` are laid out.
    fn slots(&self, messages: &[&str]) -> Vec<Rect> {
        let stack = self.stack();
        messages
            .iter()
            .map(|m| bounds(stack, labelled(stack, m)))
            .collect()
    }

    /// One frame of the runner's loop: layout, where the resolver rebuilds
    /// the stack; the presence tick; and the overlay's scene-cache pass, from
    /// which a removed card's ghost is frozen. Returns whether anything is
    /// still in flight.
    fn frame(&mut self) -> bool {
        self.harness.layout(&mut self.tree).expect("layout");
        let context = self.harness.context_mut();
        context.resolve_images(&mut self.tree, 1.0);
        let animating = context
            .interaction_state_mut()
            .update_presence_animations(&mut self.tree, DT);
        let keys: Vec<String> = self.tree.overlays().map(|o| o.key.clone()).collect();
        for key in keys {
            if let Some(overlay) = self.tree.overlay_mut(&key) {
                let _ = overlay.generate_clipped_scene(&lumina::InteractionContext::new(), 0.0);
            }
        }
        animating
    }

    /// Runs frames until nothing is in flight.
    fn settle(&mut self) {
        assert!(
            (0..600).any(|_| !self.frame()),
            "the stack settles within 30 s"
        );
    }

    fn draw(&mut self) -> Vec<u8> {
        self.harness.draw(&self.tree).expect("draw")
    }

    /// The stack's overlay tree.
    fn stack(&self) -> &ViewTree {
        self.tree
            .overlays()
            .map(|o| &o.tree)
            .find(|t| t.find_view_by_key("toast-stack").is_some())
            .expect("the stack is an overlay")
    }
}

/// Collects `pixels` for review as `name`.
fn collect(name: &str, pixels: &[u8]) {
    capture(name, pixels, HOST_WIDTH, HOST_HEIGHT).expect("capture");
}

/// Asserts the settled stack holds the cards announcing `messages`, oldest
/// at the top, against the frame's bottom-right corner at the theme's large
/// space, the theme's gap apart, none moved or faded.
#[track_caller]
fn assert_stack(host: &Host, messages: &[&str]) {
    let stack = host.stack();
    let cards: Vec<ViewId> = messages.iter().map(|m| labelled(stack, m)).collect();
    assert_eq!(
        children(stack, keyed(stack, "toast-stack")),
        cards,
        "the cards, oldest at the top"
    );
    let tokens = host.tree.design_tokens();
    let (gap, inset) = (tokens.space(Space::Md), tokens.space(Space::Lg));
    for (message, &card) in messages.iter().zip(&cards) {
        assert_eq!(
            right(bounds(stack, card)),
            HOST_WIDTH as f32 - inset,
            "{message} hugs the trailing edge"
        );
        assert!(
            stack
                .get_node_transform(card)
                .is_none_or(|t| *t == lumina::NodeTransform::default()),
            "{message} rests in its slot"
        );
    }
    for pair in cards.windows(2) {
        assert_eq!(
            bounds(stack, pair[1]).y - bottom(bounds(stack, pair[0])),
            gap,
            "the gap between cards"
        );
    }
    let last = bounds(stack, *cards.last().expect("a stack has cards"));
    assert_eq!(
        bottom(last),
        HOST_HEIGHT as f32 - inset,
        "the newest card hugs the bottom edge"
    );
}

/// Where the accent bar of colour `accent` is centred along row `y`, in
/// columns `from..to` over a flat `ground`: the centroid of how far each
/// pixel moved from the ground toward the accent. A bar drawn at any
/// opacity moves a pixel by its coverage times that opacity, in the gamma
/// space the runner blends in, so the centroid is the bar's centre whatever
/// its opacity.
fn accent_centre(
    pixels: &[u8],
    y: u32,
    from: u32,
    to: u32,
    ground: [f32; 3],
    accent: Color,
) -> f32 {
    let a = srgb(accent);
    let toward = [0, 1, 2].map(|c| a[c] - ground[c]);
    let length = toward.iter().map(|d| d * d).sum::<f32>();
    let (mut sum, mut weight) = (0.0, 0.0);
    for x in from..to {
        let p = pixel(pixels, HOST_WIDTH, x, y);
        let moved = (0..3)
            .map(|c| (f32::from(p[c]) - ground[c]) * toward[c])
            .sum::<f32>()
            / length;
        let w = moved.max(0.0);
        sum += w * (x as f32 + 0.5);
        weight += w;
    }
    sum / weight
}

/// Three toasts shown at once slide in together from 24 px past the
/// trailing edge as they fade in, on the snappy spring, through the
/// resolver's rebuild of the stack every frame, and settle against the
/// bottom-right corner.
#[test]
fn toast_host_enter() {
    let mut host = Host::new();
    host.show(&SHOWN, "Undo");
    let theme = theme();
    let mut entered = 0.0;
    for frame in 0..3 {
        host.frame();
        let pixels = host.draw();
        collect(&format!("toast_host_enter_{frame:02}"), &pixels);
        let stack = host.stack();
        let mut progress = None;
        for (message, variant) in SHOWN {
            let (card, parts) = toast_card(stack, message);
            let t = *stack
                .get_node_transform(card)
                .expect("an entering card is transformed");
            assert!(
                (t.offset.0 - SLIDE * (1.0 - t.opacity)).abs() < 1e-3 && t.offset.1 == 0.0,
                "frame {frame}: {message} slides in from {SLIDE} px as it fades in: {t:?}"
            );
            assert!(
                progress.is_none_or(|p| p == t.opacity),
                "frame {frame}: the cards enter together"
            );
            progress = Some(t.opacity);

            let bar = bounds(stack, parts[0]);
            let (x, y) = (bar.x + t.offset.0, middle(bar) as u32);
            let ground = pixel(&pixels, HOST_WIDTH, (x + bar.width + 6.0) as u32, y);
            let centre = accent_centre(
                &pixels,
                y,
                (x - 6.0) as u32,
                (x + bar.width + 5.0) as u32,
                [0, 1, 2].map(|c| f32::from(ground[c])),
                accent(&*theme, variant),
            );
            assert!(
                (centre - (x + bar.width / 2.0)).abs() <= 1.0,
                "frame {frame}: {message}'s accent bar is drawn centred at {centre}, \
                 its transform puts it at {}",
                x + bar.width / 2.0
            );
        }
        let progress = progress.expect("the stack has cards");
        assert!(progress > entered, "frame {frame}: the cards fade back out");
        entered = progress;
        if frame == 0 {
            let (first, _) = spring_step(0.0, 0.0, 1.0, Transition::SNAPPY, DT);
            assert!(
                (progress - first).abs() < 1e-4,
                "the first frame is {progress} of the way in; the snappy spring is {first}"
            );
        }
    }

    host.settle();
    let pixels = host.draw();
    collect("toast_host_enter_05", &pixels);
    assert_stack(&host, &SHOWN.map(|(message, _)| message));
    let stack = host.stack();
    for (message, variant) in SHOWN {
        let (_, parts) = toast_card(stack, message);
        assert_bar_reads(
            &pixels,
            HOST_WIDTH,
            bounds(stack, parts[0]),
            accent(&*theme, variant),
            &format!("{message}'s accent bar"),
        );
    }
}

/// The columns, first and last, where two frames differ inside `rows`.
fn differing_columns(a: &[u8], b: &[u8], rows: Rect) -> Option<(f32, f32)> {
    let mut span: Option<(u32, u32)> = None;
    for y in rows.y as u32..bottom(rows) as u32 {
        for x in 0..HOST_WIDTH {
            if pixel(a, HOST_WIDTH, x, y) != pixel(b, HOST_WIDTH, x, y) {
                span = Some(span.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))));
            }
        }
    }
    span.map(|(lo, hi)| (lo as f32, hi as f32))
}

/// The largest difference, in levels, between two frames inside `rows`.
fn largest_difference(a: &[u8], b: &[u8], rows: Rect) -> u8 {
    let mut largest = 0;
    for y in rows.y as u32..bottom(rows) as u32 {
        for x in 0..HOST_WIDTH {
            let (p, q) = (pixel(a, HOST_WIDTH, x, y), pixel(b, HOST_WIDTH, x, y));
            for c in 0..3 {
                largest = largest.max(p[c].abs_diff(q[c]));
            }
        }
    }
    largest
}

/// Dismissing the middle toast: its ghost slides 24 px right and fades from
/// its slot, Undo label whole, while File saved glides down to close the
/// gap on the same spring; Connection lost never moves, and the stack
/// settles as the two toasts shown alone.
///
/// The Undo label is found by drawing a twin host through the same frames
/// whose middle toast's action is blank: the label's ink is the only
/// difference, at any opacity and over whatever lies beneath it.
#[test]
fn toast_host_middle_dismiss() {
    let (mut undo, mut twin) = (Host::new(), Host::new());
    let (ids, twin_ids) = (undo.show(&SHOWN, "Undo"), twin.show(&SHOWN, " "));
    undo.settle();
    twin.settle();
    let messages = SHOWN.map(|(message, _)| message);
    let slots = undo.slots(&messages);
    assert_eq!(twin.slots(&messages), slots, "the twin is laid out alike");
    let (l0, l1) =
        differing_columns(&undo.draw(), &twin.draw(), slots[1]).expect("the live card draws Undo");
    let gap = undo.tree.design_tokens().space(Space::Md);

    undo.host.dismiss(ids[1]);
    twin.host.dismiss(twin_ids[1]);
    let mut frames = Vec::new();
    let (mut slid, mut faded) = (0.0, u8::MAX);
    for frame in 0..6 {
        undo.frame();
        twin.frame();
        let (pixels, plain) = (undo.draw(), twin.draw());
        collect(&format!("toast_host_middle_dismiss_{frame:02}"), &pixels);

        let stack = undo.stack();
        let saved = labelled(stack, "File saved");
        let to = bounds(stack, saved);
        assert_eq!(
            (to.x, to.width, to.height, bottom(to) + gap),
            (slots[0].x, slots[0].width, slots[0].height, slots[2].y),
            "frame {frame}: File saved is laid out a gap above Connection lost"
        );
        let glide = stack
            .get_node_transform(saved)
            .map_or(0.0, |t| t.offset.1 / (slots[0].y - to.y));
        let lost = labelled(stack, "Connection lost");
        assert_eq!(
            bounds(stack, lost),
            slots[2],
            "frame {frame}: Connection lost stays"
        );
        assert!(
            stack
                .get_node_transform(lost)
                .is_none_or(|t| *t == lumina::NodeTransform::default()),
            "frame {frame}: Connection lost never moves"
        );

        let ink = differing_columns(&pixels, &plain, slots[1]);
        if frame < 2 {
            let (x0, x1) = ink.unwrap_or_else(|| panic!("frame {frame}: the ghost draws Undo"));
            let shift = x0 - l0;
            assert!(
                (x1 - l1 - shift).abs() <= 1.0,
                "frame {frame}: the ghost's Undo is whole, columns {x0}–{x1} against {l0}–{l1} live"
            );
            let expected = SLIDE * (1.0 - glide);
            assert!(
                (shift - expected).abs() <= 1.0,
                "frame {frame}: the ghost slid {shift} px; the spring File saved glides on puts it at {expected}"
            );
            assert!(shift > slid, "frame {frame}: the ghost slides back");
            slid = shift;
            let strength = largest_difference(&pixels, &plain, slots[1]);
            assert!(strength < faded, "frame {frame}: the ghost fades back in");
            faded = strength;
        } else if frame >= 3 {
            // Frame 2's ghost is at about 1% opacity: some of its ink rounds
            // away, so its span says nothing, but from frame 3 on there is none.
            assert!(
                pixels == plain,
                "frame {frame}: the ghost is gone, Undo inks columns {ink:?}"
            );
        }
        frames.push(pixels);
    }

    compare_renders(
        "toast_host_middle_dismiss_04",
        &frames[5],
        &frames[4],
        HOST_WIDTH,
        HOST_HEIGHT,
        Fuzz::EXACT,
    )
    .expect("the stack has settled by frame 4");
    let mut alone = Host::new();
    alone.show(&[SHOWN[0], SHOWN[2]], "Undo");
    alone.settle();
    assert_stack(&alone, &["File saved", "Connection lost"]);
    compare_renders(
        "toast_host_middle_dismiss_05",
        &alone.draw(),
        &frames[5],
        HOST_WIDTH,
        HOST_HEIGHT,
        Fuzz::EXACT,
    )
    .expect("the stack settles as the two toasts shown alone");
}

// =============================================================================
// Keyboard
// =============================================================================

/// A page of two buttons, keyed `before` and `after`, under a `ToastHost`,
/// driven from the keyboard as the runner drives it.
struct Keyboard {
    harness: WidgetTestHarness,
    tree: ViewTree,
    host: ToastHost,
}

impl Keyboard {
    /// The page under a host with no timer: every toast stays.
    fn new() -> Self {
        Self::under(|_| ToastHost::new())
    }

    /// The page under a host that dismisses its toasts on the harness's
    /// timers, which [`advance`](Self::advance) runs.
    fn timed() -> Self {
        Self::under(|harness| {
            let state = harness.context_mut().interaction_state_mut();
            ToastHost::with_timer(state.timer_handle())
        })
    }

    fn under(host: impl FnOnce(&mut WidgetTestHarness) -> ToastHost) -> Self {
        use lumina_ui::widgets::button;
        let mut harness = harness(HOST_WIDTH, HOST_HEIGHT);
        let host = host(&mut harness);
        let page = View::new()
            .child(button("Before").key("before").build())
            .child(button("After").key("after").build())
            .toasts(&host);
        let tree = harness.view_to_tree(page).expect("tree");
        Self {
            harness,
            tree,
            host,
        }
    }

    /// Shows a toast that stays, offering `action`, and returns how often
    /// the action has run.
    fn show(&mut self, message: &str, action: &str) -> std::rc::Rc<std::cell::Cell<u32>> {
        let runs = std::rc::Rc::new(std::cell::Cell::new(0));
        let card = toast(message).action(action).on_action({
            let runs = runs.clone();
            move || runs.set(runs.get() + 1)
        });
        self.host.show(card, std::time::Duration::ZERO);
        self.frame();
        runs
    }

    /// Shows a toast offering `action` that dismisses itself after `seconds`.
    fn show_for(&mut self, message: &str, action: &str, seconds: u64) {
        self.host.show(
            toast(message).action(action),
            std::time::Duration::from_secs(seconds),
        );
        self.frame();
    }

    /// Lets `seconds` pass on the timers, then runs a frame.
    fn advance(&mut self, seconds: f32) {
        let state = self.harness.context_mut().interaction_state_mut();
        state.tick_timers(seconds);
        self.frame();
    }

    /// Moves the pointer to (`x`, `y`) in the window, then runs a frame.
    fn point_at(&mut self, x: f32, y: f32) {
        self.harness.pointer(
            &mut self.tree,
            lumina::PointerEventKind::Move,
            lumina::PointerEvent::new(x, y),
        );
        self.frame();
    }

    /// The middle of the card announcing `message`.
    fn middle_of(&self, message: &str) -> (f32, f32) {
        let stack = self
            .tree
            .overlays()
            .map(|o| &o.tree)
            .find(|t| t.find_view_by_key("toast-stack").is_some())
            .expect("the stack is an overlay");
        let card = bounds(stack, labelled(stack, message));
        (card.x + card.width / 2.0, card.y + card.height / 2.0)
    }

    /// One frame of the runner's loop as far as focus goes: the layout, where
    /// the resolver rebuilds the stack, then the callbacks that build
    /// registered.
    fn frame(&mut self) {
        self.harness.layout(&mut self.tree).expect("layout");
        lumina_ui::run_post_build(self.harness.context_mut().interaction_state_mut());
    }

    fn press(&mut self, key: lumina::Key) {
        let state = self.harness.context_mut().interaction_state_mut();
        self.tree.handle_key_event(
            state,
            lumina::KeyEvent::down(key, lumina::Modifiers::default()),
        );
        self.frame();
    }

    fn focused(&mut self) -> Option<String> {
        let state = self.harness.context_mut().interaction_state_mut();
        state.focused().map(str::to_owned)
    }

    /// Presses Tab `presses` times and returns what each landed on.
    fn tab(&mut self, presses: usize) -> Vec<String> {
        (0..presses)
            .map(|_| {
                self.press(lumina::Key::Tab);
                self.focused().expect("Tab focuses a view")
            })
            .collect()
    }
}

/// Tab reaches a toast's buttons after the page's own controls, and goes on
/// round to the first of those.
#[test]
fn tab_reaches_a_toasts_buttons_after_the_pages_controls() {
    let mut keyboard = Keyboard::new();
    keyboard.show("Item deleted", "Undo");

    assert_eq!(
        keyboard.tab(5),
        [
            "before",
            "after",
            "toast-0-action",
            "toast-0-dismiss",
            "before"
        ]
    );
}

/// Space on a toast's action runs it and the toast goes. Focus does not stay
/// on a button that is gone: the next Tab starts from the page's first
/// control.
#[test]
fn space_on_a_toasts_action_runs_it() {
    let mut keyboard = Keyboard::new();
    let undone = keyboard.show("Item deleted", "Undo");
    assert_eq!(keyboard.tab(3)[2], "toast-0-action");

    keyboard.press(lumina::Key::Space);

    assert_eq!(undone.get(), 1);
    assert_eq!(keyboard.host.visible_count(), 0);
    assert_eq!(keyboard.focused(), None);
    assert_eq!(keyboard.tab(1), ["before"]);
}

/// Escape dismisses the toast one of whose buttons has keyboard focus,
/// without running its action.
#[test]
fn escape_dismisses_the_focused_toast() {
    let mut keyboard = Keyboard::new();
    let undone = keyboard.show("Item deleted", "Undo");
    assert_eq!(keyboard.tab(3)[2], "toast-0-action");

    keyboard.press(lumina::Key::Escape);

    assert_eq!(keyboard.host.visible_count(), 0);
    assert_eq!(undone.get(), 0);
}

/// The focus shortcut's action moves focus onto the newest toast's first
/// button, and asked again moves it back to the view it came from.
#[test]
fn toggling_focus_goes_to_the_newest_toast_and_back() {
    let mut keyboard = Keyboard::new();
    keyboard.show("Item deleted", "Undo");
    keyboard.show("Upload failed", "Retry");
    assert_eq!(keyboard.tab(2)[1], "after");

    assert!(keyboard.host.toggle_focus());
    keyboard.frame();
    assert_eq!(keyboard.focused().as_deref(), Some("toast-1-action"));

    assert!(keyboard.host.toggle_focus());
    keyboard.frame();
    assert_eq!(keyboard.focused().as_deref(), Some("after"));
}

/// A toast dismissed from the keyboard gives focus back to the view the
/// shortcut took it from.
#[test]
fn a_dismissed_toast_returns_focus_to_where_it_was_taken_from() {
    let mut keyboard = Keyboard::new();
    keyboard.show("Item deleted", "Undo");
    assert_eq!(keyboard.tab(2)[1], "after");
    assert!(keyboard.host.toggle_focus());
    keyboard.frame();
    assert_eq!(keyboard.focused().as_deref(), Some("toast-0-action"));

    keyboard.press(lumina::Key::Escape);

    assert_eq!(keyboard.host.visible_count(), 0);
    assert_eq!(keyboard.focused().as_deref(), Some("after"));
}

/// With no toast to focus, asking for focus does nothing and says so.
#[test]
fn toggling_focus_without_a_toast_does_nothing() {
    let mut keyboard = Keyboard::new();
    assert_eq!(keyboard.tab(1), ["before"]);

    assert!(!keyboard.host.toggle_focus());
    keyboard.frame();

    assert_eq!(keyboard.focused().as_deref(), Some("before"));
}

/// Tab onto a toast's action draws the theme's focus ring round it: the
/// ring's band, its offset outside the button, over what the card showed
/// there before.
#[test]
fn a_focused_toast_action_wears_the_focus_ring() {
    use crate::common::inspect::onto;

    let mut host = Host::new();
    host.show(&SHOWN[1..2], "Undo");
    host.settle();
    let unfocused = host.draw();

    let state = host.harness.context_mut().interaction_state_mut();
    host.tree.handle_key_event(
        state,
        lumina::KeyEvent::down(lumina::Key::Tab, lumina::Modifiers::default()),
    );
    assert_eq!(state.focused(), Some("toast-0-action"));
    host.settle();
    // The runner's layout gives each overlay's views their state springs.
    let state = host.harness.context_mut().interaction_state_mut();
    let ambient = ThemeContext::current_theme().motion_profile().transition();
    for overlay in host.tree.overlays() {
        state.init_animations_from_tree(&overlay.tree, ambient);
    }
    state.settle_animations();
    let focused = host.draw();
    collect("toast_action_focused", &focused);

    let focus = theme().focus_ring().clone();
    let stack = host.stack();
    let action = bounds(stack, keyed(stack, "toast-0-action"));
    assert!(
        [action.x, action.y, action.width]
            .iter()
            .all(|v| v.fract() == 0.0),
        "the action sits on whole pixels: {action:?}"
    );
    // The band's middle row above the button's straight top edge is whole.
    let x = (action.x + action.width / 2.0) as u32;
    let y = action.y as u32 - (focus.offset + 1.0 + (focus.width / 2.0).floor()) as u32;
    let before = pixel(&unfocused, HOST_WIDTH, x, y);
    let ground = [before[0], before[1], before[2]].map(f32::from);
    assert_reads(
        pixel(&focused, HOST_WIDTH, x, y),
        onto(focus.color, ground),
        1.0,
        "the band above the action",
    );
    assert_ne!(
        pixel(&focused, HOST_WIDTH, x, y),
        before,
        "the ring shows against the card"
    );
}

// =============================================================================
// Timing
// =============================================================================

/// A toast with keyboard focus does not expire however long focus stays, and
/// once focus leaves it runs out the time it had left.
#[test]
fn a_focused_toast_waits_and_then_runs_out_its_time() {
    let mut keyboard = Keyboard::timed();
    keyboard.show_for("Item deleted", "Undo", 4);
    keyboard.advance(1.0);
    assert_eq!(keyboard.tab(3)[2], "toast-0-action");

    keyboard.advance(60.0);
    assert_eq!(keyboard.host.visible_count(), 1, "held while focused");

    // A timed toast has no dismiss button, so its action is the last stop
    // and Tab goes on round to the page.
    assert_eq!(keyboard.tab(1), ["before"]);
    keyboard.advance(2.9);
    assert_eq!(keyboard.host.visible_count(), 1, "3 s were left");
    keyboard.advance(0.2);
    assert_eq!(keyboard.host.visible_count(), 0);
}

/// The pointer over one toast holds every toast's timer, so none leaves and
/// reflows the stack under it. When the pointer goes they all run on.
#[test]
fn the_pointer_over_a_toast_holds_the_whole_stack() {
    let mut keyboard = Keyboard::timed();
    keyboard.show_for("Item deleted", "Undo", 4);
    keyboard.show_for("Upload failed", "Retry", 4);

    let (x, y) = keyboard.middle_of("Upload failed");
    keyboard.point_at(x, y);
    keyboard.advance(60.0);
    assert_eq!(keyboard.host.visible_count(), 2, "held while hovered");

    keyboard.point_at(4.0, 4.0);
    keyboard.advance(3.9);
    assert_eq!(keyboard.host.visible_count(), 2, "4 s were left");
    keyboard.advance(0.2);
    assert_eq!(keyboard.host.visible_count(), 0);
}

/// A toast that arrives while the stack is held waits with the rest.
#[test]
fn a_toast_shown_while_the_stack_is_held_waits_too() {
    let mut keyboard = Keyboard::timed();
    keyboard.show_for("Item deleted", "Undo", 4);
    let (x, y) = keyboard.middle_of("Item deleted");
    keyboard.point_at(x, y);

    keyboard.show_for("Upload failed", "Retry", 4);
    keyboard.advance(60.0);

    assert_eq!(keyboard.host.visible_count(), 2);
}

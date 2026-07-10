# Scroll Physics Primitive — pointer

✅ **Done** (Stage 1, merged 2026-05-31). The scroll **physics**
(`ScrollState`/`AxisState`: momentum, rubber-band, bounce spring, velocity
estimation) moved **down into Lumina** as the `lumina::Scroller` primitive.
lumina-ui keeps the *widgets* — scrollbar visuals, `ScrollController`'s theme/fade
glue, the `scroll_view`/`list`/`tree_view`/`table` builders — which are now thin
**readers** of the primitive (`ScrollState` stays as a re-export alias).

This also fixed the long-standing macOS overscroll bug (flick past an edge
overscrolled to ~−100px instead of the rubber-band's ~−23px): the OS-momentum guard
in `list.rs` keyed on `phase == ScrollPhase::Unknown`, which winit never delivers, so
the guard was dead and momentum accumulated past the edge. The fix adds a real
`ScrollEvent.momentum` signal reconstructed in Lumina's winit layer. Ground-truth
trackpad testing then fixed three follow-ons (reversal halt, bounce sawtooth, double
bounce) — see the canonical doc.

**Canonical design + migration plan (system of record):**
`lumina/docs/implementation_plans/SCROLL_PHYSICS_PRIMITIVE_PLAN.md`

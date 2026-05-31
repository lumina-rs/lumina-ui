# Scroll Physics Primitive — pointer

The scroll **physics** (`ScrollState`/`AxisState`: momentum, rubber-band, bounce
spring, velocity estimation) is moving **down into Lumina** as the `lumina::Scroller`
primitive. lumina-ui keeps the *widgets* — scrollbar visuals, `ScrollController`'s
theme/fade glue, the `scroll_view`/`list`/`tree_view`/`table` builders — which become
thin **readers** of the primitive (`ScrollState` stays as a re-export alias).

This also fixes the long-standing macOS overscroll bug (flick past an edge
overscrolls to ~−100px instead of the rubber-band's ~−23px): the OS-momentum guard
in `list.rs` keys on `phase == ScrollPhase::Unknown`, which winit never delivers, so
the guard is dead and momentum accumulates past the edge. The fix adds a real
`ScrollEvent.momentum` signal reconstructed in Lumina's winit layer.

**Canonical design + migration plan (system of record):**
`lumina/docs/implementation_plans/SCROLL_PHYSICS_PRIMITIVE_PLAN.md`

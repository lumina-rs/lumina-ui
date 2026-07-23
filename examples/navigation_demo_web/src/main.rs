//! Navigation Demo — browser harness.
//!
//! The same scene as `cargo run --example navigation_demo --features overlays`,
//! run through the app runner's wasm path. On a phone this exercises the
//! interactive gestures with real touch: edge back-swipe (drag from the left
//! edge), sheet swipe-to-dismiss (drag the filters sheet down), and drawer
//! swipe-to-dismiss (drag the menu back toward its edge).
//!
//! # Running
//!
//! ```bash
//! cd examples/navigation_demo_web
//! trunk serve --release --address 0.0.0.0
//! ```
//!
//! then open the printed URL from a phone on the same network (needs a
//! WebGPU-capable browser — recent Chrome).

#[path = "../../navigation_demo.rs"]
mod demo;

fn main() {
    demo::main()
}

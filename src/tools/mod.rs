//! Developer tools for lumina-ui applications.
//!
//! This module provides:
//!
//! - **Visual Inspector** (`inspector` feature) — interactive element tree,
//!   tabbed properties, search, and live editing
//! - **Performance Profiler** (`profiler` feature) — frame timeline, CPU/GPU
//!   breakdown, and resource gauges
//! - **Trace Scope** (`trace-viewer` feature) — 5-lens visual flight-recorder
//!   inspector (frame filmstrip, CPU/GPU flamegraph with baseline ghost diff,
//!   spatial wireframe heatmap, state-machine swimlanes, and resource counters)

/// Which edge of the screen a developer-tool panel is docked to.
#[cfg(any(feature = "inspector", feature = "profiler"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DockSide {
    /// Right edge (default for the inspector).
    Right,
    /// Left edge (default for the profiler).
    Left,
}

#[cfg(feature = "inspector")]
mod element_tree;
#[cfg(feature = "inspector")]
mod inspector_panel;
#[cfg(feature = "inspector")]
mod property_panel;

#[cfg(feature = "profiler")]
mod profiler_panel;
#[cfg(feature = "profiler")]
mod profiler_sections;

#[cfg(feature = "trace-viewer")]
mod trace_scope_panel;
#[cfg(feature = "trace-viewer")]
mod trace_scope_sections;

#[cfg(any(feature = "inspector", feature = "profiler"))]
mod panel_chrome;
#[cfg(any(feature = "inspector", feature = "profiler", feature = "trace-viewer"))]
mod ramp;
#[cfg(any(feature = "inspector", feature = "profiler", feature = "trace-viewer"))]
pub(crate) use ramp::ToolText;

#[cfg(feature = "inspector")]
pub use element_tree::ElementInfo;
#[cfg(feature = "inspector")]
pub use inspector_panel::{InspectorPanel, PropertyEdit};
#[cfg(feature = "profiler")]
pub use profiler_panel::ProfilerPanel;
#[doc(hidden)]
#[cfg(all(feature = "profiler", feature = "testing"))]
pub use profiler_panel::{FrameDetail, ProfileSnapshot, TimelineBar};
#[cfg(feature = "trace-viewer")]
pub use trace_scope_panel::{
    FlamegraphViewMode, TraceScopeCallbacks, TraceScopeConfig, TraceScopePanel, WireframeLayer,
};

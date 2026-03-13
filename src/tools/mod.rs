//! Developer tools for lumina-ui applications.
//!
//! This module provides the **Tier 2 Visual Inspector** — an interactive panel
//! built with lumina-ui widgets that extends lumina's core Inspector (Tier 1).
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────┐
//! │  InspectorPanel (lumina-ui)                          │
//! │  Element tree, tabbed properties, search, editing    │
//! └────────────────────────┬────────────────────────────┘
//!                          │ reads
//! ┌────────────────────────▼────────────────────────────┐
//! │  Inspector (lumina core)                             │
//! │  Canvas overlay, hover/select, InspectorData        │
//! └─────────────────────────────────────────────────────┘
//! ```
//!
//! The panel does **not** replace the core inspector — it wraps it, reading
//! from [`WidgetSnapshot`](lumina::tools::WidgetSnapshot) for the tree view
//! and [`InspectorData`](lumina::tools::InspectorData) for property display.
//!
//! # Quick Start
//!
//! ```ignore
//! use lumina_ui::tools::InspectorPanel;
//!
//! let mut panel = InspectorPanel::new();
//!
//! // In your frame loop:
//! panel.sync(&view_tree, &inspector);
//!
//! if let Some(panel_view) = panel.build_view() {
//!     // Render the panel on top of your app
//! }
//! ```

mod element_tree;
mod inspector_panel;
mod property_panel;

pub use element_tree::ElementInfo;
pub use inspector_panel::{DockSide, InspectorPanel, PropertyEdit};

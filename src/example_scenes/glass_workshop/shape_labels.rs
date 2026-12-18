//! Shape-dependent labels and enabled-state for the Displacement tab.
//!
//! Several `BackdropConfig` displacement fields change meaning with the
//! shape: `displacement_strength` is magnification for a lens but wave
//! amplitude for a ripple, `displacement_ior` is IOR for a lens but wave
//! frequency for a ripple. The inspector must reflect this rather than
//! showing a static label, and must disable `displacement_edge_strength`
//! for shapes where the shader ignores it.
//!
//! The mapping is the canonical one from `docs/completed/GLASS_WORKSHOP_PLAN.md`
//! ("Shape-dependent parameter semantics"). Lumina's own docs at
//! `src/compositor/config.rs:369–398` are the upstream source of truth;
//! if they drift, update this table.
//!
//! Pure functions, no theme/state — consumed by `inspector.rs` during
//! its reactive rebuild.

use lumina::DisplacementShape;

/// Label for `BackdropConfig::displacement_strength` under the given shape.
pub fn strength_label(shape: DisplacementShape) -> &'static str {
    match shape {
        DisplacementShape::None => "Strength",
        DisplacementShape::ConvexLens | DisplacementShape::ConcaveLens => "Magnification",
        DisplacementShape::Ripple => "Wave amplitude",
        DisplacementShape::HeatHaze => "Distortion",
        DisplacementShape::Swirl => "Rotation (rad)",
        DisplacementShape::EdgeBand => "Unused",
        _ => "Strength",
    }
}

/// Label for `BackdropConfig::displacement_ior` under the given shape.
/// The field is named `ior` but is a general secondary parameter whose
/// meaning changes per shape.
pub fn ior_label(shape: DisplacementShape) -> &'static str {
    match shape {
        DisplacementShape::None => "Secondary",
        DisplacementShape::ConvexLens | DisplacementShape::ConcaveLens => "IOR",
        DisplacementShape::Ripple => "Wave frequency",
        DisplacementShape::HeatHaze => "Noise scale",
        DisplacementShape::Swirl => "Falloff exponent",
        DisplacementShape::EdgeBand => "Unused",
        _ => "Secondary",
    }
}

/// Whether `BackdropConfig::displacement_edge_strength` has an effect
/// under the given shape. Only lens shapes use it — Ripple/HeatHaze/Swirl
/// ignore it in the shader, so the inspector greys it out.
pub fn edge_enabled(shape: DisplacementShape) -> bool {
    matches!(
        shape,
        DisplacementShape::ConvexLens | DisplacementShape::ConcaveLens
    )
}

/// Whether the shape is the edge band, whose two parameters (pull and
/// width, logical px) live in their own fields rather than the
/// strength/secondary pair the other shapes share.
pub fn is_edge_band(shape: DisplacementShape) -> bool {
    shape == DisplacementShape::EdgeBand
}

/// Whether the displacement fields should be shown at all. When `None`,
/// the shader runs no displacement; the inspector collapses the whole
/// block to a single "No displacement" note so editors aren't fiddling
/// with no-op sliders.
pub fn displacement_visible(shape: DisplacementShape) -> bool {
    shape != DisplacementShape::None
}

/// All `DisplacementShape` variants in the order the inspector's shape
/// select exposes them — `None` first so the default lands at index 0.
pub const ALL: [DisplacementShape; 7] = [
    DisplacementShape::None,
    DisplacementShape::ConvexLens,
    DisplacementShape::ConcaveLens,
    DisplacementShape::Ripple,
    DisplacementShape::HeatHaze,
    DisplacementShape::Swirl,
    DisplacementShape::EdgeBand,
];

/// Human-readable name for each shape; parallel to [`ALL`].
pub const ALL_LABELS: [&str; 7] = [
    "None",
    "Convex lens",
    "Concave lens",
    "Ripple",
    "Heat haze",
    "Swirl",
    "Edge band",
];

/// Select-index ↔ `DisplacementShape` conversion. The inspector reads a
/// `Signal<Option<usize>>` for the shape dropdown and needs to map the
/// index back to the enum on change.
pub fn from_index(idx: usize) -> DisplacementShape {
    ALL.get(idx).copied().unwrap_or(DisplacementShape::None)
}

/// Inverse of [`from_index`]. Used when seeding the dropdown from the
/// current material so the selected row matches the shape in flight.
pub fn to_index(shape: DisplacementShape) -> usize {
    ALL.iter().position(|&s| s == shape).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strength_label_changes_with_shape() {
        assert_eq!(
            strength_label(DisplacementShape::ConvexLens),
            "Magnification"
        );
        assert_eq!(strength_label(DisplacementShape::Ripple), "Wave amplitude");
        assert_eq!(strength_label(DisplacementShape::HeatHaze), "Distortion");
        assert_eq!(strength_label(DisplacementShape::Swirl), "Rotation (rad)");
    }

    #[test]
    fn ior_label_changes_with_shape() {
        assert_eq!(ior_label(DisplacementShape::ConvexLens), "IOR");
        assert_eq!(ior_label(DisplacementShape::Ripple), "Wave frequency");
        assert_eq!(ior_label(DisplacementShape::Swirl), "Falloff exponent");
    }

    #[test]
    fn select_index_matches_the_shape_id() {
        // `from_index` is fed `displacement_shape as usize` straight from
        // the config, so the select order must equal the enum's ids.
        for (i, shape) in ALL.iter().enumerate() {
            assert_eq!(*shape as usize, i);
            assert_eq!(to_index(*shape), i);
        }
    }

    #[test]
    fn edge_enabled_only_for_lenses() {
        assert!(edge_enabled(DisplacementShape::ConvexLens));
        assert!(edge_enabled(DisplacementShape::ConcaveLens));
        assert!(!edge_enabled(DisplacementShape::Ripple));
        assert!(!edge_enabled(DisplacementShape::HeatHaze));
        assert!(!edge_enabled(DisplacementShape::Swirl));
        assert!(!edge_enabled(DisplacementShape::None));
    }

    #[test]
    fn displacement_visible_hides_none() {
        assert!(!displacement_visible(DisplacementShape::None));
        assert!(displacement_visible(DisplacementShape::ConvexLens));
        assert!(displacement_visible(DisplacementShape::Swirl));
    }

    #[test]
    fn index_roundtrip() {
        for shape in ALL {
            assert_eq!(from_index(to_index(shape)), shape);
        }
    }

    #[test]
    fn from_out_of_range_index_falls_back_to_none() {
        assert_eq!(from_index(99), DisplacementShape::None);
    }

    #[test]
    fn label_array_matches_shape_array_length() {
        assert_eq!(ALL.len(), ALL_LABELS.len());
    }
}

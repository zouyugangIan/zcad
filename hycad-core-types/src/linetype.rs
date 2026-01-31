//! Linetype definitions for DXF compatibility
//!
//! This module defines linetype structures that match AutoCAD/DXF standards.
//! Linetypes define the dash-gap patterns used for rendering non-continuous lines.

use crate::Point2D;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Complete linetype definition from DXF LTYPE table
#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
    PartialEq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
#[archive_attr(derive(bytecheck::CheckBytes))]
pub struct LinetypeDefinition {
    /// Linetype name (e.g., "DASHED", "CENTER", "HIDDEN")
    pub name: String,
    /// Description of the linetype pattern
    pub description: String,
    /// Total pattern length (sum of all element lengths)
    pub pattern_length: f64,
    /// Elements that make up the pattern
    pub elements: Vec<LinetypeElement>,
}

/// Elements that make up a linetype pattern
#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
    PartialEq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
#[archive_attr(derive(bytecheck::CheckBytes))]
pub enum LinetypeElement {
    /// Dash segment (positive length, pen down)
    Dash(f64),
    /// Gap segment (positive length, pen up)
    Gap(f64),
    /// Dot (zero length)
    Dot,
    /// Text element (complex linetype)
    Text {
        text: String,
        style: String,
        scale: f64,
        rotation: f64,
        offset: Point2D,
    },
    /// Shape element (complex linetype)
    Shape {
        shape_number: i32,
        style: String,
        scale: f64,
        rotation: f64,
        offset: Point2D,
    },
}

/// Linetype table from DXF drawing
#[derive(
    Debug, Clone, Serialize, Deserialize, Default, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
#[archive_attr(derive(bytecheck::CheckBytes))]
pub struct LinetypeTable {
    pub linetypes: HashMap<String, LinetypeDefinition>,
}

impl LinetypeTable {
    /// Create a new empty linetype table
    pub fn new() -> Self {
        Self {
            linetypes: HashMap::new(),
        }
    }

    /// Create linetype table with standard AutoCAD linetypes
    pub fn with_standard_linetypes() -> Self {
        let mut table = Self::new();

        // Add standard linetypes
        table.add(LinetypeDefinition::continuous());
        table.add(LinetypeDefinition::dashed());
        table.add(LinetypeDefinition::dotted());
        table.add(LinetypeDefinition::dashdot());
        table.add(LinetypeDefinition::center());
        table.add(LinetypeDefinition::hidden());
        table.add(LinetypeDefinition::phantom());

        table
    }

    /// Add a linetype definition
    pub fn add(&mut self, linetype: LinetypeDefinition) {
        self.linetypes
            .insert(linetype.name.to_uppercase(), linetype);
    }

    /// Get a linetype by name (case-insensitive)
    pub fn get(&self, name: &str) -> Option<&LinetypeDefinition> {
        self.linetypes.get(&name.to_uppercase())
    }

    /// Get linetype or return CONTINUOUS as fallback
    pub fn get_or_continuous(&self, name: &str) -> LinetypeDefinition {
        self.linetypes
            .get(&name.to_uppercase())
            .cloned()
            .unwrap_or_else(LinetypeDefinition::continuous)
    }

    /// Check if a linetype exists
    pub fn contains(&self, name: &str) -> bool {
        self.linetypes.contains_key(&name.to_uppercase())
    }

    /// Get all linetype names
    pub fn names(&self) -> Vec<&String> {
        self.linetypes.keys().collect()
    }
}

impl LinetypeDefinition {
    /// Create CONTINUOUS linetype (solid line)
    pub fn continuous() -> Self {
        Self {
            name: "CONTINUOUS".to_string(),
            description: "Solid line".to_string(),
            pattern_length: 0.0,
            elements: vec![],
        }
    }

    /// Create DASHED linetype
    pub fn dashed() -> Self {
        Self {
            name: "DASHED".to_string(),
            description: "Dashed __ __ __ __ __ __ __ __ __ __ __ __ __ _".to_string(),
            pattern_length: 19.05, // 0.75 inches in mm
            elements: vec![
                LinetypeElement::Dash(12.7), // 0.5 inch dash
                LinetypeElement::Gap(6.35),  // 0.25 inch gap
            ],
        }
    }

    /// Create DOTTED linetype
    pub fn dotted() -> Self {
        Self {
            name: "DOTTED".to_string(),
            description: "Dotted . . . . . . . . . . . . . . . . . . . .".to_string(),
            pattern_length: 6.35, // 0.25 inches in mm
            elements: vec![
                LinetypeElement::Dot,
                LinetypeElement::Gap(6.35), // 0.25 inch gap
            ],
        }
    }

    /// Create DASHDOT linetype
    pub fn dashdot() -> Self {
        Self {
            name: "DASHDOT".to_string(),
            description: "Dash dot __ . __ . __ . __ . __ . __ . __ . __".to_string(),
            pattern_length: 25.4, // 1.0 inch in mm
            elements: vec![
                LinetypeElement::Dash(12.7), // 0.5 inch dash
                LinetypeElement::Gap(3.175), // 0.125 inch gap
                LinetypeElement::Dot,
                LinetypeElement::Gap(3.175), // 0.125 inch gap
            ],
        }
    }

    /// Create CENTER linetype
    pub fn center() -> Self {
        Self {
            name: "CENTER".to_string(),
            description: "Center ____ _ ____ _ ____ _ ____ _ ____ _ ____".to_string(),
            pattern_length: 50.8, // 2.0 inches in mm
            elements: vec![
                LinetypeElement::Dash(31.75), // 1.25 inch dash
                LinetypeElement::Gap(6.35),   // 0.25 inch gap
                LinetypeElement::Dash(6.35),  // 0.25 inch dash
                LinetypeElement::Gap(6.35),   // 0.25 inch gap
            ],
        }
    }

    /// Create HIDDEN linetype
    pub fn hidden() -> Self {
        Self {
            name: "HIDDEN".to_string(),
            description: "Hidden __ __ __ __ __ __ __ __ __ __ __ __ __ __".to_string(),
            pattern_length: 9.525, // 0.375 inches in mm
            elements: vec![
                LinetypeElement::Dash(6.35), // 0.25 inch dash
                LinetypeElement::Gap(3.175), // 0.125 inch gap
            ],
        }
    }

    /// Create PHANTOM linetype
    pub fn phantom() -> Self {
        Self {
            name: "PHANTOM".to_string(),
            description: "Phantom ______  __  __  ______  __  __  ______".to_string(),
            pattern_length: 63.5, // 2.5 inches in mm
            elements: vec![
                LinetypeElement::Dash(31.75), // 1.25 inch dash
                LinetypeElement::Gap(6.35),   // 0.25 inch gap
                LinetypeElement::Dash(6.35),  // 0.25 inch dash
                LinetypeElement::Gap(6.35),   // 0.25 inch gap
                LinetypeElement::Dash(6.35),  // 0.25 inch dash
                LinetypeElement::Gap(6.35),   // 0.25 inch gap
            ],
        }
    }

    /// Generate dash pattern for rendering (simplified, ignoring text/shapes)
    /// Returns alternating dash/gap lengths scaled by the given factor
    pub fn generate_dash_pattern(&self, scale: f64) -> Vec<f32> {
        if self.elements.is_empty() {
            // Continuous line - no pattern
            return vec![];
        }

        let mut pattern = Vec::new();

        for element in &self.elements {
            match element {
                LinetypeElement::Dash(length) => {
                    pattern.push((*length * scale) as f32);
                }
                LinetypeElement::Gap(length) => {
                    pattern.push((*length * scale) as f32);
                }
                LinetypeElement::Dot => {
                    // Represent dot as very small dash
                    pattern.push((0.1 * scale) as f32);
                }
                LinetypeElement::Text { .. } | LinetypeElement::Shape { .. } => {
                    // Fallback: render complex elements as small dash
                    pattern.push((1.0 * scale) as f32);
                }
            }
        }

        pattern
    }

    /// Check if this is a continuous (solid) linetype
    pub fn is_continuous(&self) -> bool {
        self.elements.is_empty() || self.name.to_uppercase() == "CONTINUOUS"
    }

    /// Get the total pattern length scaled
    pub fn scaled_pattern_length(&self, scale: f64) -> f64 {
        self.pattern_length * scale
    }
}

/// Linetype reference for entities
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LinetypeRef {
    /// Use the linetype of the layer this entity belongs to
    ByLayer,
    /// Use the linetype of the block this entity is inserted in
    ByBlock,
    /// Use a specific named linetype
    Named(String),
}

impl Default for LinetypeRef {
    fn default() -> Self {
        LinetypeRef::ByLayer
    }
}

impl LinetypeRef {
    /// Check if this is ByLayer
    pub fn is_by_layer(&self) -> bool {
        matches!(self, LinetypeRef::ByLayer)
    }

    /// Check if this is ByBlock
    pub fn is_by_block(&self) -> bool {
        matches!(self, LinetypeRef::ByBlock)
    }

    /// Get the linetype name if this is a named reference
    pub fn name(&self) -> Option<&str> {
        match self {
            LinetypeRef::Named(name) => Some(name),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standard_linetypes() {
        let table = LinetypeTable::with_standard_linetypes();

        // Should have all standard linetypes
        assert!(table.get("CONTINUOUS").is_some());
        assert!(table.get("DASHED").is_some());
        assert!(table.get("DOTTED").is_some());
        assert!(table.get("DASHDOT").is_some());
        assert!(table.get("CENTER").is_some());
        assert!(table.get("HIDDEN").is_some());
        assert!(table.get("PHANTOM").is_some());
    }

    #[test]
    fn test_case_insensitive_lookup() {
        let table = LinetypeTable::with_standard_linetypes();

        assert!(table.get("dashed").is_some());
        assert!(table.get("DASHED").is_some());
        assert!(table.get("Dashed").is_some());
    }

    #[test]
    fn test_continuous_linetype() {
        let continuous = LinetypeDefinition::continuous();
        assert!(continuous.is_continuous());
        assert!(continuous.generate_dash_pattern(1.0).is_empty());
    }

    #[test]
    fn test_dashed_pattern() {
        let dashed = LinetypeDefinition::dashed();
        assert!(!dashed.is_continuous());

        let pattern = dashed.generate_dash_pattern(1.0);
        assert_eq!(pattern.len(), 2);
        assert!((pattern[0] - 12.7).abs() < 0.01); // Dash
        assert!((pattern[1] - 6.35).abs() < 0.01); // Gap
    }

    #[test]
    fn test_pattern_scaling() {
        let dashed = LinetypeDefinition::dashed();

        let pattern_1x = dashed.generate_dash_pattern(1.0);
        let pattern_2x = dashed.generate_dash_pattern(2.0);

        // 2x scale should double the lengths
        assert!((pattern_2x[0] - pattern_1x[0] * 2.0).abs() < 0.01);
        assert!((pattern_2x[1] - pattern_1x[1] * 2.0).abs() < 0.01);
    }

    #[test]
    fn test_get_or_continuous() {
        let table = LinetypeTable::with_standard_linetypes();

        // Existing linetype
        let dashed = table.get_or_continuous("DASHED");
        assert_eq!(dashed.name, "DASHED");

        // Non-existing linetype should return CONTINUOUS
        let unknown = table.get_or_continuous("UNKNOWN_LINETYPE");
        assert_eq!(unknown.name, "CONTINUOUS");
    }

    #[test]
    fn test_linetype_ref() {
        let by_layer = LinetypeRef::ByLayer;
        assert!(by_layer.is_by_layer());
        assert!(!by_layer.is_by_block());
        assert!(by_layer.name().is_none());

        let named = LinetypeRef::Named("DASHED".to_string());
        assert!(!named.is_by_layer());
        assert_eq!(named.name(), Some("DASHED"));
    }
}

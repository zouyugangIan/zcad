//! Linetype resolution and pattern generation
//!
//! This module handles:
//! - Resolution of ByLayer/ByBlock/Named linetypes to concrete definitions
//! - Generation of dash patterns for rendering
//! - Linetype scale factor application

use hycad_core_types::{Layer, LinetypeDefinition, LinetypeRef, LinetypeTable};

/// Linetype resolver for handling ByLayer/ByBlock inheritance
/// and generating dash patterns for rendering
#[derive(Debug, Clone)]
pub struct LinetypeResolver {
    /// Linetype table containing all definitions
    linetypes: LinetypeTable,
    /// Global linetype scale factor
    global_scale: f64,
}

impl Default for LinetypeResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl LinetypeResolver {
    /// Create a new LinetypeResolver with standard linetypes
    pub fn new() -> Self {
        Self {
            linetypes: LinetypeTable::with_standard_linetypes(),
            global_scale: 1.0,
        }
    }

    /// Create a LinetypeResolver with a custom linetype table
    pub fn with_table(table: LinetypeTable) -> Self {
        Self {
            linetypes: table,
            global_scale: 1.0,
        }
    }

    /// Set the global linetype scale factor
    pub fn set_global_scale(&mut self, scale: f64) {
        self.global_scale = scale.max(0.01);
    }

    /// Get the global linetype scale factor
    pub fn global_scale(&self) -> f64 {
        self.global_scale
    }

    /// Add a linetype definition to the table
    pub fn add_linetype(&mut self, linetype: LinetypeDefinition) {
        self.linetypes.add(linetype);
    }

    /// Resolve a linetype reference to a concrete definition
    ///
    /// Resolution order:
    /// 1. Named linetype - look up in table
    /// 2. ByLayer - use layer's linetype (or CONTINUOUS if not set)
    /// 3. ByBlock - use block's linetype (or CONTINUOUS if not set)
    ///
    /// Falls back to CONTINUOUS if linetype not found.
    pub fn resolve(
        &self,
        linetype_ref: &LinetypeRef,
        layer: Option<&Layer>,
        block_linetype: Option<&str>,
    ) -> LinetypeDefinition {
        match linetype_ref {
            LinetypeRef::Named(name) => {
                self.linetypes.get_or_continuous(name)
            }
            LinetypeRef::ByLayer => {
                // Get linetype from layer
                // For now, layers don't have linetype field, so return CONTINUOUS
                // TODO: Add linetype field to Layer struct
                if let Some(_layer) = layer {
                    // layer.linetype would be used here
                    LinetypeDefinition::continuous()
                } else {
                    LinetypeDefinition::continuous()
                }
            }
            LinetypeRef::ByBlock => {
                // Get linetype from block context
                if let Some(name) = block_linetype {
                    self.linetypes.get_or_continuous(name)
                } else {
                    LinetypeDefinition::continuous()
                }
            }
        }
    }

    /// Generate a dash pattern for rendering
    ///
    /// Returns a vector of alternating dash/gap lengths in pixels.
    /// Empty vector means continuous (solid) line.
    ///
    /// # Arguments
    /// * `linetype` - The linetype definition
    /// * `entity_scale` - Entity-specific linetype scale (LTSCALE)
    /// * `view_scale` - Current view/zoom scale
    pub fn generate_dash_pattern(
        &self,
        linetype: &LinetypeDefinition,
        entity_scale: f64,
        view_scale: f64,
    ) -> Vec<f32> {
        if linetype.is_continuous() {
            return vec![];
        }

        // Combined scale: global * entity * view
        let combined_scale = self.global_scale * entity_scale * view_scale;

        linetype.generate_dash_pattern(combined_scale)
    }

    /// Resolve and generate dash pattern in one call
    pub fn resolve_and_generate(
        &self,
        linetype_ref: &LinetypeRef,
        layer: Option<&Layer>,
        block_linetype: Option<&str>,
        entity_scale: f64,
        view_scale: f64,
    ) -> Vec<f32> {
        let linetype = self.resolve(linetype_ref, layer, block_linetype);
        self.generate_dash_pattern(&linetype, entity_scale, view_scale)
    }

    /// Check if a linetype exists in the table
    pub fn has_linetype(&self, name: &str) -> bool {
        self.linetypes.contains(name)
    }

    /// Get a linetype by name
    pub fn get_linetype(&self, name: &str) -> Option<&LinetypeDefinition> {
        self.linetypes.get(name)
    }

    /// Get all linetype names
    pub fn linetype_names(&self) -> Vec<&String> {
        self.linetypes.names()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolver_creation() {
        let resolver = LinetypeResolver::new();
        assert!(resolver.has_linetype("CONTINUOUS"));
        assert!(resolver.has_linetype("DASHED"));
    }

    #[test]
    fn test_resolve_named() {
        let resolver = LinetypeResolver::new();
        let linetype_ref = LinetypeRef::Named("DASHED".to_string());
        
        let resolved = resolver.resolve(&linetype_ref, None, None);
        assert_eq!(resolved.name, "DASHED");
    }

    #[test]
    fn test_resolve_unknown_falls_back() {
        let resolver = LinetypeResolver::new();
        let linetype_ref = LinetypeRef::Named("UNKNOWN_TYPE".to_string());
        
        let resolved = resolver.resolve(&linetype_ref, None, None);
        assert_eq!(resolved.name, "CONTINUOUS");
    }

    #[test]
    fn test_resolve_bylayer() {
        let resolver = LinetypeResolver::new();
        let linetype_ref = LinetypeRef::ByLayer;
        
        let resolved = resolver.resolve(&linetype_ref, None, None);
        assert_eq!(resolved.name, "CONTINUOUS");
    }

    #[test]
    fn test_resolve_byblock() {
        let resolver = LinetypeResolver::new();
        let linetype_ref = LinetypeRef::ByBlock;
        
        // Without block context
        let resolved = resolver.resolve(&linetype_ref, None, None);
        assert_eq!(resolved.name, "CONTINUOUS");
        
        // With block context
        let resolved = resolver.resolve(&linetype_ref, None, Some("DASHED"));
        assert_eq!(resolved.name, "DASHED");
    }

    #[test]
    fn test_generate_continuous_pattern() {
        let resolver = LinetypeResolver::new();
        let continuous = LinetypeDefinition::continuous();
        
        let pattern = resolver.generate_dash_pattern(&continuous, 1.0, 1.0);
        assert!(pattern.is_empty());
    }

    #[test]
    fn test_generate_dashed_pattern() {
        let resolver = LinetypeResolver::new();
        let dashed = LinetypeDefinition::dashed();
        
        let pattern = resolver.generate_dash_pattern(&dashed, 1.0, 1.0);
        assert!(!pattern.is_empty());
        assert_eq!(pattern.len(), 2); // dash + gap
    }

    #[test]
    fn test_global_scale() {
        let mut resolver = LinetypeResolver::new();
        resolver.set_global_scale(2.0);
        
        let dashed = LinetypeDefinition::dashed();
        
        let pattern_1x = LinetypeResolver::new().generate_dash_pattern(&dashed, 1.0, 1.0);
        let pattern_2x = resolver.generate_dash_pattern(&dashed, 1.0, 1.0);
        
        // 2x global scale should double the pattern lengths
        assert!((pattern_2x[0] - pattern_1x[0] * 2.0).abs() < 0.01);
    }

    #[test]
    fn test_combined_scale() {
        let resolver = LinetypeResolver::new();
        let dashed = LinetypeDefinition::dashed();
        
        let pattern_1x = resolver.generate_dash_pattern(&dashed, 1.0, 1.0);
        let pattern_combined = resolver.generate_dash_pattern(&dashed, 2.0, 3.0);
        
        // Combined scale of 6x (2 * 3)
        assert!((pattern_combined[0] - pattern_1x[0] * 6.0).abs() < 0.01);
    }
}

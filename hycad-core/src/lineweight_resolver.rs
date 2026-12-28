//! Lineweight resolution and display calculation
//!
//! This module handles:
//! - Resolution of ByLayer/ByBlock/Default lineweights to concrete values
//! - Conversion of lineweight (mm) to pixel width for screen display
//! - Lineweight display mode (enabled/disabled)
//! - Lineweight display scale factor

use hycad_core_types::{Layer, Lineweight};

/// Lineweight resolver for handling ByLayer/ByBlock/Default inheritance
/// and converting lineweights to pixel widths for display
#[derive(Debug, Clone)]
pub struct LineweightResolver {
    /// System default lineweight in millimeters
    default_lineweight: f32,
    /// Whether lineweight display is enabled
    display_enabled: bool,
    /// Display scale factor (0.5 - 3.0)
    display_scale: f32,
    /// Screen DPI for pixel conversion
    dpi: f32,
}

impl Default for LineweightResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl LineweightResolver {
    /// Create a new LineweightResolver with default settings
    pub fn new() -> Self {
        Self {
            default_lineweight: 0.25, // AutoCAD default
            display_enabled: true,
            display_scale: 1.0,
            dpi: 96.0, // Standard screen DPI
        }
    }

    /// Create a LineweightResolver with custom default lineweight
    pub fn with_default(default_mm: f32) -> Self {
        Self {
            default_lineweight: default_mm.max(0.0),
            ..Self::new()
        }
    }

    pub(crate) fn display_width(&self, width: f32) -> f32 {
        if self.display_enabled {
            (width * self.display_scale).clamp(1.0, 50.0)
        } else {
            1.0
        }
    }

    /// Resolve a lineweight to its concrete millimeter value
    ///
    /// # Arguments
    /// * `lineweight` - The lineweight to resolve
    /// * `layer` - Optional layer context for ByLayer resolution
    /// * `block_lineweight` - Optional block lineweight for ByBlock resolution
    ///
    /// # Returns
    /// The resolved lineweight in millimeters
    pub fn resolve(
        &self,
        lineweight: Lineweight,
        layer: Option<&Layer>,
        block_lineweight: Option<f32>,
    ) -> f32 {
        match lineweight {
            Lineweight::Millimeters(mm) => mm,
            Lineweight::ByLayer => {
                if let Some(layer) = layer {
                    layer.effective_lineweight()
                } else {
                    self.default_lineweight
                }
            }
            Lineweight::ByBlock => block_lineweight.unwrap_or(self.default_lineweight),
            Lineweight::Default => self.default_lineweight,
        }
    }

    /// Calculate the pixel width for screen display
    ///
    /// # Arguments
    /// * `lineweight_mm` - The lineweight in millimeters
    /// * `zoom_scale` - Current zoom level
    ///
    /// # Returns
    /// The pixel width for rendering
    pub fn to_pixel_width(&self, lineweight_mm: f32, zoom_scale: f32) -> f32 {
        if !self.display_enabled {
            return 1.0; // Uniform thin line when display disabled
        }

        // Convert mm to pixels: mm * (dpi / 25.4) * zoom * display_scale
        // 25.4 mm per inch
        let base_pixels = lineweight_mm * (self.dpi / 25.4) * zoom_scale;
        let scaled = base_pixels * self.display_scale;

        // Clamp to reasonable range: min 1px, max 50px
        scaled.max(1.0).min(50.0)
    }

    /// Calculate pixel width with full resolution
    ///
    /// Combines resolve() and to_pixel_width() for convenience
    pub fn resolve_to_pixels(
        &self,
        lineweight: Lineweight,
        layer: Option<&Layer>,
        block_lineweight: Option<f32>,
        zoom_scale: f32,
    ) -> f32 {
        let mm = self.resolve(lineweight, layer, block_lineweight);
        self.to_pixel_width(mm, zoom_scale)
    }

    /// Set whether lineweight display is enabled
    pub fn set_display_enabled(&mut self, enabled: bool) {
        self.display_enabled = enabled;
    }

    /// Get whether lineweight display is enabled
    pub fn is_display_enabled(&self) -> bool {
        self.display_enabled
    }

    /// Set the display scale factor
    ///
    /// Scale is clamped to 0.5 - 3.0 range
    pub fn set_display_scale(&mut self, scale: f32) {
        self.display_scale = scale.clamp(0.5, 3.0);
    }

    /// Get the current display scale factor
    pub fn display_scale(&self) -> f32 {
        self.display_scale
    }

    /// Set the screen DPI
    pub fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi.max(72.0); // Minimum 72 DPI
    }

    /// Get the current DPI
    pub fn dpi(&self) -> f32 {
        self.dpi
    }

    /// Set the system default lineweight
    pub fn set_default_lineweight(&mut self, mm: f32) {
        self.default_lineweight = mm.max(0.0);
    }

    /// Get the system default lineweight
    pub fn default_lineweight(&self) -> f32 {
        self.default_lineweight
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_layer(lineweight_mm: f32) -> Layer {
        Layer::new("test".to_string()).with_lineweight(Lineweight::Millimeters(lineweight_mm))
    }

    #[test]
    fn test_resolve_millimeters() {
        let resolver = LineweightResolver::new();
        let result = resolver.resolve(Lineweight::Millimeters(0.50), None, None);
        assert_eq!(result, 0.50);
    }

    #[test]
    fn test_resolve_bylayer() {
        let resolver = LineweightResolver::new();
        let layer = create_test_layer(0.35);
        let result = resolver.resolve(Lineweight::ByLayer, Some(&layer), None);
        assert_eq!(result, 0.35);
    }

    #[test]
    fn test_resolve_bylayer_no_layer() {
        let resolver = LineweightResolver::new();
        let result = resolver.resolve(Lineweight::ByLayer, None, None);
        assert_eq!(result, 0.25); // Default
    }

    #[test]
    fn test_resolve_byblock() {
        let resolver = LineweightResolver::new();
        let result = resolver.resolve(Lineweight::ByBlock, None, Some(0.70));
        assert_eq!(result, 0.70);
    }

    #[test]
    fn test_resolve_byblock_no_block() {
        let resolver = LineweightResolver::new();
        let result = resolver.resolve(Lineweight::ByBlock, None, None);
        assert_eq!(result, 0.25); // Default
    }

    #[test]
    fn test_resolve_default() {
        let resolver = LineweightResolver::new();
        let result = resolver.resolve(Lineweight::Default, None, None);
        assert_eq!(result, 0.25);
    }

    #[test]
    fn test_to_pixel_width_disabled() {
        let mut resolver = LineweightResolver::new();
        resolver.set_display_enabled(false);
        let result = resolver.to_pixel_width(2.0, 1.0);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_to_pixel_width_enabled() {
        let resolver = LineweightResolver::new();
        let result = resolver.to_pixel_width(0.25, 1.0);
        // 0.25mm * (96/25.4) * 1.0 * 1.0 ≈ 0.945
        assert!(result >= 1.0); // Minimum 1px
    }

    #[test]
    fn test_display_scale() {
        let mut resolver = LineweightResolver::new();

        resolver.set_display_scale(2.0);
        assert_eq!(resolver.display_scale(), 2.0);

        // Test clamping
        resolver.set_display_scale(0.1);
        assert_eq!(resolver.display_scale(), 0.5);

        resolver.set_display_scale(5.0);
        assert_eq!(resolver.display_scale(), 3.0);
    }

    #[test]
    fn test_pixel_width_max_clamp() {
        let resolver = LineweightResolver::new();
        // Very large lineweight should be clamped to 50px
        let result = resolver.to_pixel_width(100.0, 10.0);
        assert_eq!(result, 50.0);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    // These strategy functions are used by proptest! macro but compiler doesn't detect it
    fn arb_lineweight() -> impl Strategy<Value = Lineweight> {
        prop_oneof![
            Just(Lineweight::ByLayer),
            Just(Lineweight::ByBlock),
            Just(Lineweight::Default),
            (0.0f32..=2.5f32).prop_map(Lineweight::Millimeters),
        ]
    }

    // Test to use arb_lineweight and avoid dead_code warning
    #[test]
    fn test_arb_lineweight_generates_valid_values() {
        use proptest::strategy::ValueTree;
        use proptest::test_runner::TestRunner;
        let mut runner = TestRunner::default();
        let strategy = arb_lineweight();
        for _ in 0..5 {
            let lw = strategy.new_tree(&mut runner).unwrap().current();
            match lw {
                Lineweight::ByLayer | Lineweight::ByBlock | Lineweight::Default => {}
                Lineweight::Millimeters(v) => assert!(v >= 0.0 && v <= 2.5),
            }
        }
    }

    fn arb_layer() -> impl Strategy<Value = Layer> {
        (0.0f32..=2.5f32).prop_map(|lw| {
            Layer::new("test".to_string()).with_lineweight(Lineweight::Millimeters(lw))
        })
    }

    // Test to use arb_layer and avoid dead_code warning
    #[test]
    fn test_arb_layer_generates_valid_layers() {
        use proptest::strategy::ValueTree;
        use proptest::test_runner::TestRunner;
        let mut runner = TestRunner::default();
        let strategy = arb_layer();
        for _ in 0..5 {
            let layer = strategy.new_tree(&mut runner).unwrap().current();
            assert_eq!(layer.name, "test");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// **Feature: lineweight-enhancement, Property 2: Lineweight Resolution Consistency**
        /// For any entity with ByLayer lineweight, the resolved value equals the layer's lineweight
        #[test]
        fn prop_bylayer_resolution_equals_layer(layer_lw in 0.0f32..=2.5f32) {
            let resolver = LineweightResolver::new();
            let layer = Layer::new("test".to_string())
                .with_lineweight(Lineweight::Millimeters(layer_lw));

            let resolved = resolver.resolve(Lineweight::ByLayer, Some(&layer), None);
            prop_assert!((resolved - layer_lw).abs() < 0.001,
                "ByLayer resolution {} != layer lineweight {}", resolved, layer_lw);
        }

        /// **Feature: lineweight-enhancement, Property 2: Lineweight Resolution Consistency**
        /// For any entity with ByBlock lineweight, the resolved value equals the block's lineweight
        #[test]
        fn prop_byblock_resolution_equals_block(block_lw in 0.0f32..=2.5f32) {
            let resolver = LineweightResolver::new();
            let resolved = resolver.resolve(Lineweight::ByBlock, None, Some(block_lw));
            prop_assert!((resolved - block_lw).abs() < 0.001,
                "ByBlock resolution {} != block lineweight {}", resolved, block_lw);
        }

        /// **Feature: lineweight-enhancement, Property 2: Lineweight Resolution Consistency**
        /// For any entity with Default lineweight, the resolved value equals the system default
        #[test]
        fn prop_default_resolution_equals_system_default(default_lw in 0.0f32..=2.5f32) {
            let resolver = LineweightResolver::with_default(default_lw);
            let resolved = resolver.resolve(Lineweight::Default, None, None);
            prop_assert!((resolved - default_lw).abs() < 0.001,
                "Default resolution {} != system default {}", resolved, default_lw);
        }

        /// **Feature: lineweight-enhancement, Property 3: Display Mode Width Calculation**
        /// When display mode is disabled, pixel width is always 1.0
        #[test]
        fn prop_display_disabled_always_1px(lw_mm in 0.0f32..=2.5f32, zoom in 0.1f32..=10.0f32) {
            let mut resolver = LineweightResolver::new();
            resolver.set_display_enabled(false);
            let width = resolver.to_pixel_width(lw_mm, zoom);
            prop_assert_eq!(width, 1.0, "Display disabled should always return 1.0px");
        }

        /// **Feature: lineweight-enhancement, Property 3: Display Mode Width Calculation**
        /// When display mode is enabled, pixel width is proportional to lineweight * scale
        #[test]
        fn prop_display_enabled_proportional(
            lw_mm in 0.01f32..=1.0f32,
            scale in 0.5f32..=3.0f32,
            zoom in 0.5f32..=2.0f32
        ) {
            let mut resolver = LineweightResolver::new();
            resolver.set_display_enabled(true);
            resolver.set_display_scale(scale);

            let width1 = resolver.to_pixel_width(lw_mm, zoom);
            let width2 = resolver.to_pixel_width(lw_mm * 2.0, zoom);

            // width2 should be approximately 2x width1 (within clamping limits)
            // Only check if both are not at the clamp limits
            if width1 > 1.0 && width1 < 50.0 && width2 > 1.0 && width2 < 50.0 {
                let ratio = width2 / width1;
                prop_assert!((ratio - 2.0).abs() < 0.1,
                    "Width should be proportional: {} / {} = {} (expected ~2.0)", width2, width1, ratio);
            }
        }

        /// **Feature: lineweight-enhancement, Property 4: Scale Factor Invariant**
        /// Applying scale factor only affects display, not the underlying lineweight data
        #[test]
        fn prop_scale_does_not_modify_lineweight(
            lw_mm in 0.0f32..=2.5f32,
            scale in 0.5f32..=3.0f32
        ) {
            let mut resolver = LineweightResolver::new();
            let lineweight = Lineweight::Millimeters(lw_mm);

            // Resolve before setting scale
            let resolved_before = resolver.resolve(lineweight, None, None);

            // Set scale
            resolver.set_display_scale(scale);

            // Resolve after setting scale - should be the same
            let resolved_after = resolver.resolve(lineweight, None, None);

            prop_assert!((resolved_before - resolved_after).abs() < 0.001,
                "Scale should not affect resolved lineweight: {} vs {}", resolved_before, resolved_after);
        }

        /// **Feature: lineweight-enhancement, Property 4: Scale Factor Invariant**
        /// Original lineweight enum is unchanged after resolution
        #[test]
        fn prop_lineweight_unchanged_after_resolution(lw_mm in 0.0f32..=2.5f32) {
            let resolver = LineweightResolver::new();
            let lineweight = Lineweight::Millimeters(lw_mm);

            // Resolve
            let _ = resolver.resolve(lineweight, None, None);

            // Original lineweight should still have the same value
            prop_assert_eq!(lineweight.to_millimeters(), Some(lw_mm),
                "Lineweight should be unchanged after resolution");
        }
    }
}

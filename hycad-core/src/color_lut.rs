//! Pre-computed Color and Lineweight Lookup Tables
//!
//! This module provides static lookup tables for fast color and lineweight resolution,
//! eliminating per-entity string comparisons and dynamic calculations.
//!
//! **Feature: performance-optimization**
//! **Requirements: 6.4, 6.5**

use hycad_core_types::{Color, Layer, Lineweight};
use std::collections::HashMap;

/// Pre-computed ACI (AutoCAD Color Index) to RGBA lookup table
/// 256 entries for O(1) color lookup
pub struct AciColorLut {
    /// RGBA values for each ACI index (0-255)
    /// Format: [r, g, b, a] as f32 normalized to 0.0-1.0
    colors: [[f32; 4]; 256],
}

impl AciColorLut {
    /// Create a new ACI color lookup table
    pub fn new() -> Self {
        let mut colors = [[0.0f32; 4]; 256];

        for i in 0..256 {
            let (r, g, b) = Color::aci_to_rgb(i as u8);
            colors[i] = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        }

        let mut lut = Self { colors };
        lut.set_background_is_dark(true);
        lut
    }

    /// Get RGBA color for ACI index - O(1)
    #[inline]
    pub fn get(&self, index: u8) -> [f32; 4] {
        self.colors[index as usize]
    }

    /// Get RGBA color with custom alpha - O(1)
    #[inline]
    pub fn get_with_alpha(&self, index: u8, alpha: f32) -> [f32; 4] {
        let mut color = self.colors[index as usize];
        color[3] = alpha;
        color
    }

    /// ACI 0/7 are automatic foreground colors in CAD applications.
    pub fn set_background_is_dark(&mut self, background_is_dark: bool) {
        let automatic = if background_is_dark {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        self.colors[0] = automatic;
        self.colors[7] = automatic;
    }
}

impl Default for AciColorLut {
    fn default() -> Self {
        Self::new()
    }
}

/// Standard lineweight values in millimeters
/// These are the standard AutoCAD lineweight values
pub const STANDARD_LINEWEIGHTS: [f32; 24] = [
    0.0,  // 0 - Default
    0.05, // 1
    0.09, // 2
    0.13, // 3
    0.15, // 4
    0.18, // 5
    0.20, // 6
    0.25, // 7
    0.30, // 8
    0.35, // 9
    0.40, // 10
    0.50, // 11
    0.53, // 12
    0.60, // 13
    0.70, // 14
    0.80, // 15
    0.90, // 16
    1.00, // 17
    1.06, // 18
    1.20, // 19
    1.40, // 20
    1.58, // 21
    2.00, // 22
    2.11, // 23
];

/// Pre-computed lineweight to pixel width lookup table
pub struct LineweightLut {
    /// Pixel widths for standard lineweights at 1:1 scale
    /// Index corresponds to STANDARD_LINEWEIGHTS index
    pixel_widths: [f32; 24],
    /// Scale factor (pixels per mm)
    scale: f32,
}

impl LineweightLut {
    /// Create a new lineweight lookup table with given scale
    pub fn new(pixels_per_mm: f32) -> Self {
        let mut pixel_widths = [0.0f32; 24];

        for (i, &mm) in STANDARD_LINEWEIGHTS.iter().enumerate() {
            pixel_widths[i] = (mm * pixels_per_mm).max(1.0);
        }

        Self {
            pixel_widths,
            scale: pixels_per_mm,
        }
    }

    /// Get pixel width for standard lineweight index - O(1)
    #[inline]
    pub fn get(&self, index: usize) -> f32 {
        if index < 24 {
            self.pixel_widths[index]
        } else {
            1.0 // Default
        }
    }

    /// Get pixel width for lineweight in mm - O(1)
    #[inline]
    pub fn mm_to_pixels(&self, mm: f32) -> f32 {
        (mm * self.scale).max(1.0)
    }

    /// Update scale factor
    pub fn set_scale(&mut self, pixels_per_mm: f32) {
        self.scale = pixels_per_mm;
        for (i, &mm) in STANDARD_LINEWEIGHTS.iter().enumerate() {
            self.pixel_widths[i] = (mm * pixels_per_mm).max(1.0);
        }
    }
}

impl Default for LineweightLut {
    fn default() -> Self {
        // Default: 1.0 pixels per mm for screen display (AutoCAD-compatible)
        // AutoCAD uses thin lines by default, with lineweight display off
        // This gives reasonable line widths matching AutoCAD:
        // - 0.25mm (default) = 1 pixel (minimum)
        // - 0.5mm = 1 pixel (minimum)
        // - 1.0mm = 1 pixel
        // - 2.0mm = 2 pixels
        // When lineweight display is enabled, use set_scale() to increase
        Self::new(1.0)
    }
}

/// Combined color and lineweight lookup table for layers
pub struct LayerLut {
    /// Layer index to color mapping
    layer_colors: HashMap<String, [f32; 4]>,
    /// Layer index to lineweight (in mm) mapping
    layer_lineweights: HashMap<String, f32>,
    /// Layer index to visibility mapping
    layer_visibility: HashMap<String, bool>,
}

impl LayerLut {
    /// Create a new layer lookup table
    pub fn new() -> Self {
        Self {
            layer_colors: HashMap::new(),
            layer_lineweights: HashMap::new(),
            layer_visibility: HashMap::new(),
        }
    }

    /// Build from layer HashMap
    pub fn build_from_layers(&mut self, layers: &HashMap<String, Layer>, aci_lut: &AciColorLut) {
        self.layer_colors.clear();
        self.layer_lineweights.clear();
        self.layer_visibility.clear();

        for (name, layer) in layers {
            // Resolve layer color to RGBA
            let color = match layer.color {
                Color::Index(idx) => aci_lut.get(idx),
                Color::Rgb(r, g, b) => [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
                Color::Rgba(r, g, b, a) => [
                    r as f32 / 255.0,
                    g as f32 / 255.0,
                    b as f32 / 255.0,
                    a as f32 / 255.0,
                ],
                _ => [1.0, 1.0, 1.0, 1.0], // Default white
            };
            self.layer_colors.insert(name.clone(), color);

            // Resolve layer lineweight
            let lineweight = match layer.lineweight {
                Lineweight::Millimeters(mm) => mm,
                Lineweight::Default => 0.25,
                _ => 0.25,
            };
            self.layer_lineweights.insert(name.clone(), lineweight);

            // Store visibility
            self.layer_visibility.insert(name.clone(), layer.visible);
        }
    }

    /// Get layer color - O(1)
    #[inline]
    pub fn get_color(&self, layer_name: &str) -> [f32; 4] {
        self.layer_colors
            .get(layer_name)
            .copied()
            .unwrap_or([1.0, 1.0, 1.0, 1.0])
    }

    /// Get layer lineweight in mm - O(1)
    #[inline]
    pub fn get_lineweight(&self, layer_name: &str) -> f32 {
        self.layer_lineweights
            .get(layer_name)
            .copied()
            .unwrap_or(0.25)
    }

    /// Get layer visibility - O(1)
    #[inline]
    pub fn is_visible(&self, layer_name: &str) -> bool {
        self.layer_visibility
            .get(layer_name)
            .copied()
            .unwrap_or(true)
    }

    /// Update layer color
    pub fn set_color(&mut self, layer_name: &str, color: [f32; 4]) {
        self.layer_colors.insert(layer_name.to_string(), color);
    }

    /// Update layer lineweight
    pub fn set_lineweight(&mut self, layer_name: &str, lineweight: f32) {
        self.layer_lineweights
            .insert(layer_name.to_string(), lineweight);
    }

    /// Update layer visibility
    pub fn set_visibility(&mut self, layer_name: &str, visible: bool) {
        self.layer_visibility
            .insert(layer_name.to_string(), visible);
    }
}

impl Default for LayerLut {
    fn default() -> Self {
        Self::new()
    }
}

/// Combined lookup table manager for fast color and lineweight resolution
pub struct ColorLineweightLut {
    /// ACI color lookup table
    pub aci_lut: AciColorLut,
    /// Lineweight lookup table
    pub lineweight_lut: LineweightLut,
    /// Layer lookup table
    pub layer_lut: LayerLut,
}

impl ColorLineweightLut {
    /// Create a new combined lookup table
    pub fn new() -> Self {
        Self {
            aci_lut: AciColorLut::new(),
            // Default: 4 pixels per mm for screen display
            lineweight_lut: LineweightLut::new(4.0),
            layer_lut: LayerLut::new(),
        }
    }

    /// Build layer LUT from geometry layers
    pub fn build_from_layers(&mut self, layers: &HashMap<String, Layer>) {
        self.layer_lut.build_from_layers(layers, &self.aci_lut);
    }

    pub fn set_background_is_dark(&mut self, background_is_dark: bool) {
        self.aci_lut.set_background_is_dark(background_is_dark);
    }

    /// Resolve entity color to RGBA - O(1) for most cases
    #[inline]
    pub fn resolve_color(&self, color: &Color, layer_name: &str) -> [f32; 4] {
        match color {
            Color::Index(idx) => self.aci_lut.get(*idx),
            Color::Rgb(r, g, b) => [*r as f32 / 255.0, *g as f32 / 255.0, *b as f32 / 255.0, 1.0],
            Color::Rgba(r, g, b, a) => [
                *r as f32 / 255.0,
                *g as f32 / 255.0,
                *b as f32 / 255.0,
                *a as f32 / 255.0,
            ],
            Color::ByLayer => self.layer_lut.get_color(layer_name),
            Color::ByBlock => self.aci_lut.get(7),
        }
    }

    /// Resolve entity lineweight to pixel width - O(1)
    #[inline]
    pub fn resolve_lineweight(&self, lineweight: &Lineweight, layer_name: &str) -> f32 {
        match lineweight {
            Lineweight::Millimeters(mm) => self.lineweight_lut.mm_to_pixels(*mm),
            Lineweight::ByLayer => {
                let mm = self.layer_lut.get_lineweight(layer_name);
                self.lineweight_lut.mm_to_pixels(mm)
            }
            Lineweight::ByBlock => 1.0, // Default for ByBlock
            Lineweight::Default => 1.0,
        }
    }

    /// Set lineweight scale
    pub fn set_lineweight_scale(&mut self, pixels_per_mm: f32) {
        self.lineweight_lut.set_scale(pixels_per_mm);
    }
}

impl Default for ColorLineweightLut {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aci_lut_creation() {
        let lut = AciColorLut::new();

        // Test standard colors
        let red = lut.get(1);
        assert_eq!(red, [1.0, 0.0, 0.0, 1.0]);

        let green = lut.get(3);
        assert_eq!(green, [0.0, 1.0, 0.0, 1.0]);

        let white = lut.get(7);
        assert_eq!(white, [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn test_aci_lut_with_alpha() {
        let lut = AciColorLut::new();

        let red_half = lut.get_with_alpha(1, 0.5);
        assert_eq!(red_half, [1.0, 0.0, 0.0, 0.5]);
    }

    #[test]
    fn automatic_aci_colors_follow_canvas_luminance() {
        let mut lut = AciColorLut::new();
        assert_eq!(lut.get(7), [1.0, 1.0, 1.0, 1.0]);

        lut.set_background_is_dark(false);
        assert_eq!(lut.get(0), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(lut.get(7), [0.0, 0.0, 0.0, 1.0]);
        // Explicit ACI colors are theme independent.
        assert_eq!(lut.get(1), [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn test_lineweight_lut() {
        let lut = LineweightLut::new(4.0);

        // 0.25mm at 4 pixels/mm = 1.0 pixel
        assert_eq!(lut.mm_to_pixels(0.25), 1.0);

        // 1.0mm at 4 pixels/mm = 4.0 pixels
        assert_eq!(lut.mm_to_pixels(1.0), 4.0);
    }

    #[test]
    fn test_layer_lut() {
        let mut layer_lut = LayerLut::new();
        let aci_lut = AciColorLut::new();

        let mut layers = HashMap::new();
        let mut layer = Layer::new("TestLayer".to_string());
        layer.set_color(Color::Index(1)); // Red
        layer.lineweight = Lineweight::Millimeters(0.5);
        layers.insert("TestLayer".to_string(), layer);

        layer_lut.build_from_layers(&layers, &aci_lut);

        assert_eq!(layer_lut.get_color("TestLayer"), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(layer_lut.get_lineweight("TestLayer"), 0.5);
    }

    #[test]
    fn test_combined_lut() {
        let mut lut = ColorLineweightLut::new();

        let mut layers = HashMap::new();
        let mut layer = Layer::new("Layer1".to_string());
        layer.set_color(Color::Index(3)); // Green
        layer.lineweight = Lineweight::Millimeters(0.3);
        layers.insert("Layer1".to_string(), layer);

        lut.build_from_layers(&layers);

        // Test ByLayer color resolution
        let color = lut.resolve_color(&Color::ByLayer, "Layer1");
        assert_eq!(color, [0.0, 1.0, 0.0, 1.0]);

        // Test ByLayer lineweight resolution
        let width = lut.resolve_lineweight(&Lineweight::ByLayer, "Layer1");
        assert_eq!(width, 0.3 * 4.0); // 0.3mm * 4 pixels/mm
    }

    #[test]
    fn test_lut_performance() {
        let lut = AciColorLut::new();

        // Measure time for 1 million lookups
        let start = std::time::Instant::now();
        for i in 0..1_000_000 {
            let _ = lut.get((i % 256) as u8);
        }
        let elapsed = start.elapsed();

        // 1 million lookups should complete in under 50ms (relaxed for CI/debug builds)
        assert!(
            elapsed.as_millis() < 50,
            "1 million ACI lookups took {}ms, expected < 50ms",
            elapsed.as_millis()
        );
    }
}

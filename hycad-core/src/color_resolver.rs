use hycad_core_types::{Color, Layer};
use std::collections::HashMap;

/// ColorResolver handles color resolution logic, converting all color types to final RGBA values for rendering
pub struct ColorResolver {
    /// ACI color lookup table (0-255 -> RGB)
    aci_table: Vec<(u8, u8, u8)>,
    
    /// Layer color cache for fast lookup
    layer_colors: HashMap<String, (u8, u8, u8, u8)>,
}

impl ColorResolver {
    /// Create a new ColorResolver with the complete ACI color table
    pub fn new() -> Self {
        Self {
            aci_table: Self::build_aci_table(),
            layer_colors: HashMap::new(),
        }
    }
    
    /// Build the complete AutoCAD Color Index table (0-255)
    fn build_aci_table() -> Vec<(u8, u8, u8)> {
        let mut table = Vec::with_capacity(256);
        
        for i in 0..=255 {
            table.push(Color::aci_to_rgb(i));
        }
        
        table
    }
    
    /// Resolve entity color to RGBA float array, considering layer context
    pub fn resolve_entity_color(
        &self,
        entity_color: &Color,
        layer: Option<&Layer>,
    ) -> [f32; 4] {
        // Use background-aware resolution (assuming dark background)
        let background_is_dark = true;
        let (r, g, b, a) = entity_color.resolve_with_background(layer, background_is_dark);
        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ]
    }
    
    /// Update layer color cache
    pub fn update_layer_color(&mut self, layer_name: &str, color: (u8, u8, u8, u8)) {
        self.layer_colors.insert(layer_name.to_string(), color);
    }
    
    /// Get cached layer color
    pub fn get_layer_color(&self, layer_name: &str) -> Option<(u8, u8, u8, u8)> {
        self.layer_colors.get(layer_name).copied()
    }
    
    /// Clear the layer color cache
    pub fn clear_cache(&mut self) {
        self.layer_colors.clear();
    }
    
    /// Get ACI color by index
    pub fn get_aci_color(&self, index: u8) -> (u8, u8, u8) {
        self.aci_table[index as usize]
    }
}

impl Default for ColorResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{Color, Layer};
    
    #[test]
    fn test_aci_table_size() {
        let resolver = ColorResolver::new();
        assert_eq!(resolver.aci_table.len(), 256);
    }
    
    #[test]
    fn test_standard_aci_colors() {
        let resolver = ColorResolver::new();
        
        // Test standard colors
        assert_eq!(resolver.get_aci_color(1), (255, 0, 0));     // Red
        assert_eq!(resolver.get_aci_color(2), (255, 255, 0));   // Yellow
        assert_eq!(resolver.get_aci_color(3), (0, 255, 0));     // Green
        assert_eq!(resolver.get_aci_color(4), (0, 255, 255));   // Cyan
        assert_eq!(resolver.get_aci_color(5), (0, 0, 255));     // Blue
        assert_eq!(resolver.get_aci_color(6), (255, 0, 255));   // Magenta
        assert_eq!(resolver.get_aci_color(7), (255, 255, 255)); // White
        assert_eq!(resolver.get_aci_color(8), (128, 128, 128)); // Dark Gray
        assert_eq!(resolver.get_aci_color(9), (192, 192, 192)); // Light Gray
    }
    
    #[test]
    fn test_resolve_index_color() {
        let resolver = ColorResolver::new();
        let color = Color::Index(1); // Red
        let rgba = resolver.resolve_entity_color(&color, None);
        
        assert_eq!(rgba, [1.0, 0.0, 0.0, 1.0]);
    }
    
    #[test]
    fn test_resolve_rgb_color() {
        let resolver = ColorResolver::new();
        let color = Color::Rgb(128, 200, 255);
        let rgba = resolver.resolve_entity_color(&color, None);
        
        assert!((rgba[0] - 128.0 / 255.0).abs() < 0.01);
        assert!((rgba[1] - 200.0 / 255.0).abs() < 0.01);
        assert!((rgba[2] - 255.0 / 255.0).abs() < 0.01);
        assert_eq!(rgba[3], 1.0);
    }
    
    #[test]
    fn test_resolve_rgba_color() {
        let resolver = ColorResolver::new();
        let color = Color::Rgba(100, 150, 200, 128);
        let rgba = resolver.resolve_entity_color(&color, None);
        
        assert!((rgba[0] - 100.0 / 255.0).abs() < 0.01);
        assert!((rgba[1] - 150.0 / 255.0).abs() < 0.01);
        assert!((rgba[2] - 200.0 / 255.0).abs() < 0.01);
        assert!((rgba[3] - 128.0 / 255.0).abs() < 0.01);
    }
    
    #[test]
    fn test_resolve_by_layer_color() {
        let resolver = ColorResolver::new();
        let mut layer = Layer::new("TestLayer".to_string());
        layer.set_color(Color::Index(3)); // Green
        
        let color = Color::ByLayer;
        let rgba = resolver.resolve_entity_color(&color, Some(&layer));
        
        assert_eq!(rgba, [0.0, 1.0, 0.0, 1.0]); // Green
    }
    
    #[test]
    fn test_resolve_by_layer_without_layer() {
        let resolver = ColorResolver::new();
        let color = Color::ByLayer;
        let rgba = resolver.resolve_entity_color(&color, None);
        
        // Should default to white
        assert_eq!(rgba, [1.0, 1.0, 1.0, 1.0]);
    }
    
    #[test]
    fn test_layer_color_cache() {
        let mut resolver = ColorResolver::new();
        
        // Add color to cache
        resolver.update_layer_color("Layer1", (255, 0, 0, 255));
        
        // Retrieve from cache
        let cached = resolver.get_layer_color("Layer1");
        assert_eq!(cached, Some((255, 0, 0, 255)));
        
        // Non-existent layer
        let not_found = resolver.get_layer_color("Layer2");
        assert_eq!(not_found, None);
    }
    
    #[test]
    fn test_clear_cache() {
        let mut resolver = ColorResolver::new();
        
        resolver.update_layer_color("Layer1", (255, 0, 0, 255));
        resolver.update_layer_color("Layer2", (0, 255, 0, 255));
        
        resolver.clear_cache();
        
        assert_eq!(resolver.get_layer_color("Layer1"), None);
        assert_eq!(resolver.get_layer_color("Layer2"), None);
    }
    
    #[test]
    fn test_all_aci_colors_valid() {
        let resolver = ColorResolver::new();
        
        // Test that all 256 colors are defined (no panics)
        for i in 0..=255 {
            let (_r, _g, _b) = resolver.get_aci_color(i);
            // Just verify we can get all colors without panicking
        }
    }
}

use crate::{Layer, Color, ParseError, ParseResult};
use std::collections::HashMap;
use tracing::{debug, info, warn};

/// Layer management utilities for DXF parsing
pub struct LayerManager {
    layers: HashMap<String, Layer>,
    default_layer: String,
}

impl LayerManager {
    /// Create a new layer manager
    pub fn new() -> Self {
        let mut layers = HashMap::new();
        
        // Add default layer "0" as per DXF standard
        let default_layer = Layer::new("0".to_string());
        layers.insert("0".to_string(), default_layer);
        
        Self {
            layers,
            default_layer: "0".to_string(),
        }
    }
    
    /// Add a layer to the manager
    pub fn add_layer(&mut self, layer: Layer) -> ParseResult<()> {
        let name = layer.name.clone();
        
        if self.layers.contains_key(&name) {
            warn!("Layer '{}' already exists, updating", name);
        }
        
        self.layers.insert(name.clone(), layer);
        debug!("Added layer: {}", name);
        Ok(())
    }
    
    /// Get a layer by name
    pub fn get_layer(&self, name: &str) -> Option<&Layer> {
        self.layers.get(name)
    }
    
    /// Get a mutable reference to a layer by name
    pub fn get_layer_mut(&mut self, name: &str) -> Option<&mut Layer> {
        self.layers.get_mut(name)
    }
    
    /// Get or create a layer by name
    pub fn get_or_create_layer(&mut self, name: &str) -> &mut Layer {
        if !self.layers.contains_key(name) {
            let layer = Layer::new(name.to_string());
            self.layers.insert(name.to_string(), layer);
            info!("Created new layer: {}", name);
        }
        
        self.layers.get_mut(name).unwrap()
    }
    
    /// Get all layers
    pub fn get_all_layers(&self) -> &HashMap<String, Layer> {
        &self.layers
    }
    
    /// Get all layer names
    pub fn get_layer_names(&self) -> Vec<String> {
        self.layers.keys().cloned().collect()
    }
    
    /// Check if a layer exists
    pub fn has_layer(&self, name: &str) -> bool {
        self.layers.contains_key(name)
    }
    
    /// Remove a layer by name
    pub fn remove_layer(&mut self, name: &str) -> Option<Layer> {
        if name == self.default_layer {
            warn!("Cannot remove default layer '{}'", name);
            return None;
        }
        
        let removed = self.layers.remove(name);
        if removed.is_some() {
            info!("Removed layer: {}", name);
        }
        removed
    }
    
    /// Set layer visibility
    pub fn set_layer_visibility(&mut self, name: &str, visible: bool) -> ParseResult<()> {
        match self.layers.get_mut(name) {
            Some(layer) => {
                layer.visible = visible;
                debug!("Set layer '{}' visibility to {}", name, visible);
                Ok(())
            }
            None => Err(ParseError::LayerError(format!("Layer '{}' not found", name))),
        }
    }
    
    /// Set layer lock status
    pub fn set_layer_locked(&mut self, name: &str, locked: bool) -> ParseResult<()> {
        match self.layers.get_mut(name) {
            Some(layer) => {
                layer.locked = locked;
                debug!("Set layer '{}' locked to {}", name, locked);
                Ok(())
            }
            None => Err(ParseError::LayerError(format!("Layer '{}' not found", name))),
        }
    }
    
    /// Set layer color
    pub fn set_layer_color(&mut self, name: &str, color: Color) -> ParseResult<()> {
        match self.layers.get_mut(name) {
            Some(layer) => {
                layer.color = color;
                debug!("Set layer '{}' color", name);
                Ok(())
            }
            None => Err(ParseError::LayerError(format!("Layer '{}' not found", name))),
        }
    }
    
    /// Get the default layer name
    pub fn get_default_layer(&self) -> &str {
        &self.default_layer
    }
    
    /// Set the default layer
    pub fn set_default_layer(&mut self, name: String) -> ParseResult<()> {
        if !self.layers.contains_key(&name) {
            return Err(ParseError::LayerError(format!("Layer '{}' does not exist", name)));
        }
        
        self.default_layer = name;
        info!("Set default layer to '{}'", self.default_layer);
        Ok(())
    }
    
    /// Get visible layers
    pub fn get_visible_layers(&self) -> Vec<&Layer> {
        self.layers.values().filter(|layer| layer.visible).collect()
    }
    
    /// Get unlocked layers
    pub fn get_unlocked_layers(&self) -> Vec<&Layer> {
        self.layers.values().filter(|layer| !layer.locked).collect()
    }
    
    /// Validate layer configuration
    pub fn validate(&self) -> ParseResult<()> {
        // Check if default layer exists
        if !self.layers.contains_key(&self.default_layer) {
            return Err(ParseError::LayerError(
                format!("Default layer '{}' does not exist", self.default_layer)
            ));
        }
        
        // Check for empty layer names
        for name in self.layers.keys() {
            if name.is_empty() {
                return Err(ParseError::LayerError("Empty layer name found".to_string()));
            }
        }
        
        info!("Layer configuration validated successfully");
        Ok(())
    }
    
    /// Get layer statistics
    pub fn get_statistics(&self) -> LayerStatistics {
        let total_layers = self.layers.len();
        let visible_layers = self.layers.values().filter(|l| l.visible).count();
        let locked_layers = self.layers.values().filter(|l| l.locked).count();
        
        LayerStatistics {
            total_layers,
            visible_layers,
            locked_layers,
            hidden_layers: total_layers - visible_layers,
            unlocked_layers: total_layers - locked_layers,
        }
    }
    
    /// Convert to HashMap for geometry data
    pub fn into_layers(self) -> HashMap<String, Layer> {
        self.layers
    }
}

impl Default for LayerManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about layers in the drawing
#[derive(Debug, Clone)]
pub struct LayerStatistics {
    pub total_layers: usize,
    pub visible_layers: usize,
    pub hidden_layers: usize,
    pub locked_layers: usize,
    pub unlocked_layers: usize,
}

impl LayerStatistics {
    /// Get the percentage of visible layers
    pub fn visible_percentage(&self) -> f64 {
        if self.total_layers == 0 {
            0.0
        } else {
            (self.visible_layers as f64 / self.total_layers as f64) * 100.0
        }
    }
    
    /// Get the percentage of locked layers
    pub fn locked_percentage(&self) -> f64 {
        if self.total_layers == 0 {
            0.0
        } else {
            (self.locked_layers as f64 / self.total_layers as f64) * 100.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_layer_manager_creation() {
        let manager = LayerManager::new();
        assert_eq!(manager.get_layer_names().len(), 1);
        assert!(manager.has_layer("0"));
        assert_eq!(manager.get_default_layer(), "0");
    }
    
    #[test]
    fn test_add_and_get_layer() {
        let mut manager = LayerManager::new();
        
        let layer = Layer::new("TestLayer".to_string());
        manager.add_layer(layer).unwrap();
        
        assert!(manager.has_layer("TestLayer"));
        assert_eq!(manager.get_layer_names().len(), 2);
        
        let retrieved = manager.get_layer("TestLayer").unwrap();
        assert_eq!(retrieved.name, "TestLayer");
    }
    
    #[test]
    fn test_get_or_create_layer() {
        let mut manager = LayerManager::new();
        
        // Create new layer
        let layer1 = manager.get_or_create_layer("NewLayer");
        assert_eq!(layer1.name, "NewLayer");
        assert_eq!(manager.get_layer_names().len(), 2);
        
        // Get existing layer
        let layer2 = manager.get_or_create_layer("NewLayer");
        assert_eq!(layer2.name, "NewLayer");
        assert_eq!(manager.get_layer_names().len(), 2); // Should not create duplicate
    }
    
    #[test]
    fn test_layer_visibility() {
        let mut manager = LayerManager::new();
        manager.add_layer(Layer::new("TestLayer".to_string())).unwrap();
        
        // Test setting visibility
        manager.set_layer_visibility("TestLayer", false).unwrap();
        let layer = manager.get_layer("TestLayer").unwrap();
        assert!(!layer.visible);
        
        // Test error for non-existent layer
        let result = manager.set_layer_visibility("NonExistent", true);
        assert!(result.is_err());
    }
    
    #[test]
    fn test_layer_locking() {
        let mut manager = LayerManager::new();
        manager.add_layer(Layer::new("TestLayer".to_string())).unwrap();
        
        // Test setting lock status
        manager.set_layer_locked("TestLayer", true).unwrap();
        let layer = manager.get_layer("TestLayer").unwrap();
        assert!(layer.locked);
        
        // Test error for non-existent layer
        let result = manager.set_layer_locked("NonExistent", false);
        assert!(result.is_err());
    }
    
    #[test]
    fn test_remove_layer() {
        let mut manager = LayerManager::new();
        manager.add_layer(Layer::new("TestLayer".to_string())).unwrap();
        
        // Remove regular layer
        let removed = manager.remove_layer("TestLayer");
        assert!(removed.is_some());
        assert!(!manager.has_layer("TestLayer"));
        
        // Cannot remove default layer
        let removed_default = manager.remove_layer("0");
        assert!(removed_default.is_none());
        assert!(manager.has_layer("0"));
    }
    
    #[test]
    fn test_layer_statistics() {
        let mut manager = LayerManager::new();
        
        // Add some test layers
        let mut layer1 = Layer::new("Layer1".to_string());
        layer1.visible = false;
        manager.add_layer(layer1).unwrap();
        
        let mut layer2 = Layer::new("Layer2".to_string());
        layer2.locked = true;
        manager.add_layer(layer2).unwrap();
        
        let stats = manager.get_statistics();
        assert_eq!(stats.total_layers, 3); // Including default layer "0"
        assert_eq!(stats.visible_layers, 2); // "0" and "Layer2"
        assert_eq!(stats.hidden_layers, 1); // "Layer1"
        assert_eq!(stats.locked_layers, 1); // "Layer2"
        assert_eq!(stats.unlocked_layers, 2); // "0" and "Layer1"
    }
    
    #[test]
    fn test_validation() {
        let manager = LayerManager::new();
        assert!(manager.validate().is_ok());
        
        // Test with invalid default layer
        let mut invalid_manager = LayerManager::new();
        invalid_manager.default_layer = "NonExistent".to_string();
        assert!(invalid_manager.validate().is_err());
    }
}
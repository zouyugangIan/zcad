use crate::{Command, CommandError, GeometryDelta, EntityId};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashSet;

/// Regen command - regenerates the display (recomputes all geometry)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegenCommand;

impl RegenCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Command for RegenCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Regen doesn't change geometry, it just triggers a full redraw
        // The application should handle this by reprocessing all geometry
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Regen is not undoable
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        "Regenerate Display".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "regen"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Default for RegenCommand {
    fn default() -> Self {
        Self::new()
    }
}

/// Redraw command - refreshes the screen without recomputing geometry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedrawCommand;

impl RedrawCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Command for RedrawCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Redraw doesn't change geometry, it just triggers a screen refresh
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Redraw is not undoable
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        "Redraw Screen".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "redraw"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Default for RedrawCommand {
    fn default() -> Self {
        Self::new()
    }
}

/// Display order for entities
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayOrder {
    /// Send to back (draw first)
    Back,
    /// Bring to front (draw last)
    Front,
    /// Move forward one level
    Forward,
    /// Move backward one level
    Backward,
}

/// Set Display Order command - controls drawing order of entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetDisplayOrderCommand {
    entity_ids: Vec<EntityId>,
    order: DisplayOrder,
    previous_orders: Option<Vec<(EntityId, i32)>>,
}

impl SetDisplayOrderCommand {
    pub fn new(entity_ids: Vec<EntityId>, order: DisplayOrder) -> Self {
        Self {
            entity_ids,
            order,
            previous_orders: None,
        }
    }
    
    pub fn with_previous_orders(mut self, orders: Vec<(EntityId, i32)>) -> Self {
        self.previous_orders = Some(orders);
        self
    }
}

impl Command for SetDisplayOrderCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // In a real implementation, this would update the display order metadata
        // For now, we return an empty delta
        // The application should handle this by updating entity rendering order
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore previous display orders
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        let order_str = match self.order {
            DisplayOrder::Back => "Send to Back",
            DisplayOrder::Front => "Bring to Front",
            DisplayOrder::Forward => "Bring Forward",
            DisplayOrder::Backward => "Send Backward",
        };
        format!("{} ({} entities)", order_str, self.entity_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "set_display_order"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Isolate Objects command - hides all objects except selected ones
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsolateObjectsCommand {
    entity_ids: Vec<EntityId>,
    previously_hidden: Option<HashSet<EntityId>>,
}

impl IsolateObjectsCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self {
            entity_ids,
            previously_hidden: None,
        }
    }
    
    pub fn with_previously_hidden(mut self, hidden: HashSet<EntityId>) -> Self {
        self.previously_hidden = Some(hidden);
        self
    }
}

impl Command for IsolateObjectsCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // In a real implementation, this would update visibility metadata
        // The application should hide all entities except those in entity_ids
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore previous visibility state
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        format!("Isolate {} objects", self.entity_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "isolate_objects"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Hide Objects command - hides selected objects
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HideObjectsCommand {
    entity_ids: Vec<EntityId>,
}

impl HideObjectsCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self { entity_ids }
    }
}

impl Command for HideObjectsCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // In a real implementation, this would update visibility metadata
        // The application should hide the specified entities
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Show the previously hidden entities
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        format!("Hide {} objects", self.entity_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "hide_objects"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Unhide Objects command - shows all hidden objects
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnhideObjectsCommand {
    previously_hidden: Option<HashSet<EntityId>>,
}

impl UnhideObjectsCommand {
    pub fn new() -> Self {
        Self {
            previously_hidden: None,
        }
    }
    
    pub fn with_previously_hidden(mut self, hidden: HashSet<EntityId>) -> Self {
        self.previously_hidden = Some(hidden);
        self
    }
}

impl Command for UnhideObjectsCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Show all hidden entities
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore previous hidden state
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        "Unhide All Objects".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "unhide_objects"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Default for UnhideObjectsCommand {
    fn default() -> Self {
        Self::new()
    }
}

/// Transparency mode for display
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransparencyMode {
    /// No transparency
    Off,
    /// Show transparency as defined in entity properties
    On,
    /// Show all entities as semi-transparent
    All,
}

/// Set Transparency Display command - controls transparency rendering
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetTransparencyDisplayCommand {
    mode: TransparencyMode,
    previous_mode: Option<TransparencyMode>,
}

impl SetTransparencyDisplayCommand {
    pub fn new(mode: TransparencyMode) -> Self {
        Self {
            mode,
            previous_mode: None,
        }
    }
    
    pub fn with_previous_mode(mut self, mode: TransparencyMode) -> Self {
        self.previous_mode = Some(mode);
        self
    }
}

impl Command for SetTransparencyDisplayCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // In a real implementation, this would update the renderer's transparency mode
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore previous transparency mode
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        let mode_str = match self.mode {
            TransparencyMode::Off => "Off",
            TransparencyMode::On => "On",
            TransparencyMode::All => "All",
        };
        format!("Set Transparency Display: {}", mode_str)
    }
    
    fn command_type(&self) -> &'static str {
        "set_transparency_display"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Display settings manager
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplaySettings {
    /// Hidden entity IDs
    pub hidden_entities: HashSet<EntityId>,
    
    /// Display order for entities (higher values draw on top)
    pub display_orders: std::collections::HashMap<EntityId, i32>,
    
    /// Transparency display mode
    pub transparency_mode: TransparencyMode,
    
    /// Whether to show grid
    pub show_grid: bool,
    
    /// Whether to show snap markers
    pub show_snap_markers: bool,
    
    /// Whether to show coordinate system icon
    pub show_coordinate_system: bool,
}

impl DisplaySettings {
    pub fn new() -> Self {
        Self {
            hidden_entities: HashSet::new(),
            display_orders: std::collections::HashMap::new(),
            transparency_mode: TransparencyMode::On,
            show_grid: true,
            show_snap_markers: true,
            show_coordinate_system: true,
        }
    }
    
    /// Check if an entity is visible
    pub fn is_visible(&self, entity_id: EntityId) -> bool {
        !self.hidden_entities.contains(&entity_id)
    }
    
    /// Hide an entity
    pub fn hide_entity(&mut self, entity_id: EntityId) {
        self.hidden_entities.insert(entity_id);
    }
    
    /// Show an entity
    pub fn show_entity(&mut self, entity_id: EntityId) {
        self.hidden_entities.remove(&entity_id);
    }
    
    /// Show all entities
    pub fn show_all(&mut self) {
        self.hidden_entities.clear();
    }
    
    /// Isolate specific entities (hide all others)
    pub fn isolate_entities(&mut self, entity_ids: &[EntityId], all_entity_ids: &[EntityId]) {
        let visible_set: HashSet<EntityId> = entity_ids.iter().copied().collect();
        
        for &id in all_entity_ids {
            if !visible_set.contains(&id) {
                self.hidden_entities.insert(id);
            }
        }
    }
    
    /// Get display order for an entity
    pub fn get_display_order(&self, entity_id: EntityId) -> i32 {
        self.display_orders.get(&entity_id).copied().unwrap_or(0)
    }
    
    /// Set display order for an entity
    pub fn set_display_order(&mut self, entity_id: EntityId, order: i32) {
        self.display_orders.insert(entity_id, order);
    }
    
    /// Bring entity to front
    pub fn bring_to_front(&mut self, entity_ids: &[EntityId]) {
        let max_order = self.display_orders.values().max().copied().unwrap_or(0);
        for (i, &id) in entity_ids.iter().enumerate() {
            self.display_orders.insert(id, max_order + 1 + i as i32);
        }
    }
    
    /// Send entity to back
    pub fn send_to_back(&mut self, entity_ids: &[EntityId]) {
        let min_order = self.display_orders.values().min().copied().unwrap_or(0);
        for (i, &id) in entity_ids.iter().enumerate() {
            self.display_orders.insert(id, min_order - entity_ids.len() as i32 + i as i32);
        }
    }
    
    /// Bring entity forward one level
    pub fn bring_forward(&mut self, entity_ids: &[EntityId]) {
        for &id in entity_ids {
            let current = self.get_display_order(id);
            self.display_orders.insert(id, current + 1);
        }
    }
    
    /// Send entity backward one level
    pub fn send_backward(&mut self, entity_ids: &[EntityId]) {
        for &id in entity_ids {
            let current = self.get_display_order(id);
            self.display_orders.insert(id, current - 1);
        }
    }
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self::new()
    }
}

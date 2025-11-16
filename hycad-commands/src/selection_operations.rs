use crate::{Command, CommandError, Entity, EntityId, GeometryDelta};
use crate::{SelectionSet, SelectionFilter, EntityType};
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Command for selecting all entities (with optional filter)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectAllCommand {
    filter: SelectionFilter,
    selected_ids: Vec<EntityId>,
}

impl SelectAllCommand {
    pub fn new() -> Self {
        Self {
            filter: SelectionFilter::new(),
            selected_ids: Vec::new(),
        }
    }
    
    pub fn with_filter(mut self, filter: SelectionFilter) -> Self {
        self.filter = filter;
        self
    }
    
    pub fn execute_selection(&mut self, entities: &[Entity]) -> Vec<EntityId> {
        self.selected_ids = entities
            .iter()
            .filter(|e| self.filter.matches(e))
            .map(|e| e.id())
            .collect();
        self.selected_ids.clone()
    }
    
    pub fn get_selected_ids(&self) -> &[EntityId] {
        &self.selected_ids
    }
}

impl Command for SelectAllCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        format!("Select all ({} entities)", self.selected_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "select_all"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Default for SelectAllCommand {
    fn default() -> Self {
        Self::new()
    }
}

/// Command for deselecting all entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeselectAllCommand;

impl DeselectAllCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Command for DeselectAllCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        "Deselect all".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "deselect_all"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Default for DeselectAllCommand {
    fn default() -> Self {
        Self::new()
    }
}

/// Command for selecting similar entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectSimilarCommand {
    reference_entity_id: EntityId,
    match_type: bool,
    match_layer: bool,
    match_color: bool,
    match_linetype: bool,
    selected_ids: Vec<EntityId>,
}

impl SelectSimilarCommand {
    pub fn new(reference_entity_id: EntityId) -> Self {
        Self {
            reference_entity_id,
            match_type: true,
            match_layer: true,
            match_color: true,
            match_linetype: true,
            selected_ids: Vec::new(),
        }
    }
    
    pub fn match_type(mut self, match_type: bool) -> Self {
        self.match_type = match_type;
        self
    }
    
    pub fn match_layer(mut self, match_layer: bool) -> Self {
        self.match_layer = match_layer;
        self
    }
    
    pub fn match_color(mut self, match_color: bool) -> Self {
        self.match_color = match_color;
        self
    }
    
    pub fn match_linetype(mut self, match_linetype: bool) -> Self {
        self.match_linetype = match_linetype;
        self
    }
    
    pub fn execute_selection(&mut self, entities: &[Entity]) -> Result<Vec<EntityId>, CommandError> {
        // Find the reference entity
        let reference = entities
            .iter()
            .find(|e| e.id() == self.reference_entity_id)
            .ok_or_else(|| CommandError::ExecutionFailed("Reference entity not found".to_string()))?;
        
        let ref_type = EntityType::from_entity(reference);
        let ref_layer = reference.layer();
        let ref_color = SelectionFilter::get_entity_color(reference);
        let ref_linetype = SelectionFilter::get_entity_linetype(reference);
        
        self.selected_ids = entities
            .iter()
            .filter(|e| {
                let matches_type = !self.match_type || EntityType::from_entity(e) == ref_type;
                let matches_layer = !self.match_layer || e.layer() == ref_layer;
                let matches_color = !self.match_color || SelectionFilter::get_entity_color(e) == ref_color;
                let matches_linetype = !self.match_linetype || SelectionFilter::get_entity_linetype(e) == ref_linetype;
                
                matches_type && matches_layer && matches_color && matches_linetype
            })
            .map(|e| e.id())
            .collect();
        
        Ok(self.selected_ids.clone())
    }
    
    pub fn get_selected_ids(&self) -> &[EntityId] {
        &self.selected_ids
    }
}

impl Command for SelectSimilarCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        format!("Select similar ({} entities)", self.selected_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "select_similar"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for adding entities to selection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddToSelectionCommand {
    entity_ids: Vec<EntityId>,
}

impl AddToSelectionCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self { entity_ids }
    }
    
    pub fn single(entity_id: EntityId) -> Self {
        Self::new(vec![entity_id])
    }
    
    pub fn get_entity_ids(&self) -> &[EntityId] {
        &self.entity_ids
    }
}

impl Command for AddToSelectionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        format!("Add {} entities to selection", self.entity_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "add_to_selection"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed("No entities specified".to_string()));
        }
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for removing entities from selection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoveFromSelectionCommand {
    entity_ids: Vec<EntityId>,
}

impl RemoveFromSelectionCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self { entity_ids }
    }
    
    pub fn single(entity_id: EntityId) -> Self {
        Self::new(vec![entity_id])
    }
    
    pub fn get_entity_ids(&self) -> &[EntityId] {
        &self.entity_ids
    }
}

impl Command for RemoveFromSelectionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        format!("Remove {} entities from selection", self.entity_ids.len())
    }
    
    fn command_type(&self) -> &'static str {
        "remove_from_selection"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed("No entities specified".to_string()));
        }
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Selection manager for handling all selection operations
pub struct SelectionManager {
    selection_set: SelectionSet,
    previous_selection: Vec<EntityId>,
}

impl SelectionManager {
    pub fn new() -> Self {
        Self {
            selection_set: SelectionSet::new(),
            previous_selection: Vec::new(),
        }
    }
    
    /// Get the current selection set
    pub fn get_selection_set(&self) -> &SelectionSet {
        &self.selection_set
    }
    
    /// Get a mutable reference to the selection set
    pub fn get_selection_set_mut(&mut self) -> &mut SelectionSet {
        &mut self.selection_set
    }
    
    /// Save current selection for undo
    fn save_selection(&mut self) {
        self.previous_selection = self.selection_set.get_all();
    }
    
    /// Restore previous selection
    pub fn restore_selection(&mut self) {
        self.selection_set.clear();
        for id in &self.previous_selection {
            self.selection_set.add(*id);
        }
    }
    
    /// Execute select all command
    pub fn select_all(&mut self, entities: &[Entity], filter: Option<SelectionFilter>) {
        self.save_selection();
        
        if let Some(filter) = filter {
            self.selection_set.set_filter(filter);
        }
        
        self.selection_set.select_all(entities);
    }
    
    /// Execute deselect all command
    pub fn deselect_all(&mut self) {
        self.save_selection();
        self.selection_set.clear();
    }
    
    /// Execute select similar command
    pub fn select_similar(&mut self, reference_entity: &Entity, entities: &[Entity]) {
        self.save_selection();
        self.selection_set.select_similar(reference_entity, entities);
    }
    
    /// Add entities to selection
    pub fn add_to_selection(&mut self, entity_ids: &[EntityId]) {
        self.save_selection();
        for id in entity_ids {
            self.selection_set.add(*id);
        }
    }
    
    /// Remove entities from selection
    pub fn remove_from_selection(&mut self, entity_ids: &[EntityId]) {
        self.save_selection();
        for id in entity_ids {
            self.selection_set.remove(*id);
        }
    }
    
    /// Toggle entity selection
    pub fn toggle_selection(&mut self, entity_id: EntityId) {
        self.save_selection();
        self.selection_set.toggle(entity_id);
    }
    
    /// Apply a selection filter
    pub fn apply_filter(&mut self, filter: SelectionFilter, entities: &[Entity]) {
        self.save_selection();
        self.selection_set.set_filter(filter);
        
        // Re-filter current selection
        let current = self.selection_set.get_all();
        self.selection_set.clear();
        
        for entity in entities {
            if current.contains(&entity.id()) && self.selection_set.get_filter().matches(entity) {
                self.selection_set.add(entity.id());
            }
        }
    }
    
    /// Get selected entity count
    pub fn count(&self) -> usize {
        self.selection_set.count()
    }
    
    /// Check if selection is empty
    pub fn is_empty(&self) -> bool {
        self.selection_set.is_empty()
    }
    
    /// Check if entity is selected
    pub fn is_selected(&self, entity_id: &EntityId) -> bool {
        self.selection_set.contains(entity_id)
    }
    
    /// Get all selected entity IDs
    pub fn get_selected_ids(&self) -> Vec<EntityId> {
        self.selection_set.get_all()
    }
}

impl Default for SelectionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LineStyle, Color};
    use uuid::Uuid;

    fn create_test_line(layer: &str, color: Color) -> Entity {
        let mut style = LineStyle::default();
        style.color = color;
        
        Entity::Line {
            id: Uuid::new_v4(),
            start: crate::Point2D::new(0.0, 0.0),
            end: crate::Point2D::new(10.0, 10.0),
            style,
            layer: layer.to_string(),
        }
    }

    #[test]
    fn test_select_all_command() {
        let entities = vec![
            create_test_line("Layer1", Color::Index(1)),
            create_test_line("Layer2", Color::Index(2)),
        ];
        
        let mut cmd = SelectAllCommand::new();
        let selected = cmd.execute_selection(&entities);
        
        assert_eq!(selected.len(), 2);
    }

    #[test]
    fn test_select_all_with_filter() {
        let entities = vec![
            create_test_line("Layer1", Color::Index(1)),
            create_test_line("Layer2", Color::Index(2)),
        ];
        
        let filter = SelectionFilter::by_layer(vec!["Layer1".to_string()]);
        let mut cmd = SelectAllCommand::new().with_filter(filter);
        let selected = cmd.execute_selection(&entities);
        
        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn test_select_similar_command() {
        let ref_entity = create_test_line("Layer1", Color::Index(1));
        let entities = vec![
            ref_entity.clone(),
            create_test_line("Layer1", Color::Index(1)),
            create_test_line("Layer2", Color::Index(2)),
        ];
        
        let mut cmd = SelectSimilarCommand::new(ref_entity.id());
        let selected = cmd.execute_selection(&entities).unwrap();
        
        assert_eq!(selected.len(), 2);
    }

    #[test]
    fn test_selection_manager() {
        let mut manager = SelectionManager::new();
        let entities = vec![
            create_test_line("Layer1", Color::Index(1)),
            create_test_line("Layer2", Color::Index(2)),
        ];
        
        assert!(manager.is_empty());
        
        manager.select_all(&entities, None);
        assert_eq!(manager.count(), 2);
        
        manager.deselect_all();
        assert!(manager.is_empty());
        
        // Test undo
        manager.restore_selection();
        assert_eq!(manager.count(), 2);
    }

    #[test]
    fn test_add_remove_selection() {
        let mut manager = SelectionManager::new();
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();
        
        manager.add_to_selection(&[id1]);
        assert_eq!(manager.count(), 1);
        assert!(manager.is_selected(&id1));
        
        manager.add_to_selection(&[id2]);
        assert_eq!(manager.count(), 2);
        
        manager.remove_from_selection(&[id1]);
        assert_eq!(manager.count(), 1);
        assert!(!manager.is_selected(&id1));
        assert!(manager.is_selected(&id2));
    }

    #[test]
    fn test_toggle_selection() {
        let mut manager = SelectionManager::new();
        let id = Uuid::new_v4();
        
        manager.toggle_selection(id);
        assert!(manager.is_selected(&id));
        
        manager.toggle_selection(id);
        assert!(!manager.is_selected(&id));
    }
}

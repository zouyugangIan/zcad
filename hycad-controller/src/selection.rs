//! Selection state management
//!
//! Provides persistent selection state that editing commands can read.

use std::collections::HashSet;

use hycad_core_types::EntityId;
use serde::{Deserialize, Serialize};

/// Selection mode (Window vs Crossing)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SelectionMode {
    /// Window: left-to-right, entities must be fully enclosed
    #[default]
    Window,
    /// Crossing: right-to-left, entities touching or enclosed
    Crossing,
}

/// Persistent selection state
///
/// Stores the set of currently selected entity IDs along with the
/// selection mode. This state persists across operations and can
/// be read by editing commands.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SelectionState {
    /// Set of selected entity IDs
    selected_ids: HashSet<EntityId>,
    /// Current selection mode
    mode: SelectionMode,
}

impl SelectionState {
    /// Create a new empty selection state
    pub fn new() -> Self {
        Self {
            selected_ids: HashSet::new(),
            mode: SelectionMode::Window,
        }
    }

    /// Create a selection state with specific mode
    pub fn with_mode(mode: SelectionMode) -> Self {
        Self {
            selected_ids: HashSet::new(),
            mode,
        }
    }

    /// Add an entity to selection
    pub fn add(&mut self, id: EntityId) {
        self.selected_ids.insert(id);
    }

    /// Add multiple entities to selection
    pub fn add_all(&mut self, ids: impl IntoIterator<Item = EntityId>) {
        self.selected_ids.extend(ids);
    }

    /// Remove an entity from selection
    pub fn remove(&mut self, id: &EntityId) -> bool {
        self.selected_ids.remove(id)
    }

    /// Toggle an entity's selection state
    ///
    /// If the entity is selected, it will be deselected.
    /// If the entity is not selected, it will be selected.
    pub fn toggle(&mut self, id: EntityId) {
        if self.selected_ids.contains(&id) {
            self.selected_ids.remove(&id);
        } else {
            self.selected_ids.insert(id);
        }
    }

    /// Clear all selections
    pub fn clear(&mut self) {
        self.selected_ids.clear();
    }

    /// Replace the entire selection with new IDs
    pub fn replace(&mut self, ids: impl IntoIterator<Item = EntityId>) {
        self.selected_ids.clear();
        self.selected_ids.extend(ids);
    }

    /// Check if an entity is selected
    pub fn contains(&self, id: &EntityId) -> bool {
        self.selected_ids.contains(id)
    }

    /// Get all selected entity IDs
    pub fn selected_ids(&self) -> &HashSet<EntityId> {
        &self.selected_ids
    }

    /// Get selected IDs as a vector (useful for iteration)
    pub fn selected_ids_vec(&self) -> Vec<EntityId> {
        self.selected_ids.iter().copied().collect()
    }

    /// Get the count of selected entities
    pub fn count(&self) -> usize {
        self.selected_ids.len()
    }

    /// Check if selection is empty
    pub fn is_empty(&self) -> bool {
        self.selected_ids.is_empty()
    }

    /// Set selection mode
    pub fn set_mode(&mut self, mode: SelectionMode) {
        self.mode = mode;
    }

    /// Get current selection mode
    pub fn mode(&self) -> SelectionMode {
        self.mode
    }

    /// Serialize to JSON
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Deserialize from JSON
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_selection_new() {
        let selection = SelectionState::new();
        assert!(selection.is_empty());
        assert_eq!(selection.count(), 0);
        assert_eq!(selection.mode(), SelectionMode::Window);
    }

    #[test]
    fn test_selection_add() {
        let mut selection = SelectionState::new();
        let id = Uuid::new_v4();

        selection.add(id);

        assert!(selection.contains(&id));
        assert_eq!(selection.count(), 1);
    }

    #[test]
    fn test_selection_remove() {
        let mut selection = SelectionState::new();
        let id = Uuid::new_v4();
        selection.add(id);

        let removed = selection.remove(&id);

        assert!(removed);
        assert!(!selection.contains(&id));
        assert!(selection.is_empty());
    }

    #[test]
    fn test_selection_toggle() {
        let mut selection = SelectionState::new();
        let id = Uuid::new_v4();

        selection.toggle(id);
        assert!(selection.contains(&id));

        selection.toggle(id);
        assert!(!selection.contains(&id));
    }

    #[test]
    fn test_selection_clear() {
        let mut selection = SelectionState::new();
        selection.add(Uuid::new_v4());
        selection.add(Uuid::new_v4());

        selection.clear();

        assert!(selection.is_empty());
    }

    #[test]
    fn test_selection_json_roundtrip() {
        let mut selection = SelectionState::new();
        selection.add(Uuid::new_v4());
        selection.add(Uuid::new_v4());
        selection.set_mode(SelectionMode::Crossing);

        let json = selection.to_json().unwrap();
        let restored = SelectionState::from_json(&json).unwrap();

        assert_eq!(restored.count(), selection.count());
        assert_eq!(restored.mode(), selection.mode());
        for id in selection.selected_ids() {
            assert!(restored.contains(id));
        }
    }
}

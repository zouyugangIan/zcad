//! Property-based tests for SelectionState
//!
//! **Feature: architecture-refactoring, Property 3: Selection Persistence**
//! For any SelectionState, after adding entity IDs, those IDs SHALL remain
//! in the selection until explicitly removed or cleared.

use proptest::prelude::*;
use uuid::Uuid;

use hycad_controller::{SelectionMode, SelectionState};

/// Generate a random EntityId
fn arb_entity_id() -> impl Strategy<Value = Uuid> {
    Just(()).prop_map(|_| Uuid::new_v4())
}

/// Generate a vector of random EntityIds
fn arb_entity_ids(min: usize, max: usize) -> impl Strategy<Value = Vec<Uuid>> {
    prop::collection::vec(arb_entity_id(), min..max)
}

/// Generate a random SelectionMode
fn arb_selection_mode() -> impl Strategy<Value = SelectionMode> {
    prop_oneof![Just(SelectionMode::Window), Just(SelectionMode::Crossing),]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any entity ID added to SelectionState, the ID SHALL remain in the selection.
    #[test]
    fn prop_selection_add_persists(id in arb_entity_id()) {
        let mut selection = SelectionState::new();

        selection.add(id);

        prop_assert!(selection.contains(&id));
        prop_assert_eq!(selection.count(), 1);
    }

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any set of entity IDs added to SelectionState, all IDs SHALL remain in the selection.
    #[test]
    fn prop_selection_add_all_persists(ids in arb_entity_ids(1, 20)) {
        let mut selection = SelectionState::new();

        for id in &ids {
            selection.add(*id);
        }

        for id in &ids {
            prop_assert!(selection.contains(id));
        }
        prop_assert_eq!(selection.count(), ids.len());
    }

    /// **Feature: architecture-refactoring, Property 6: Selection Clear**
    /// **Validates: Requirements 2.4**
    ///
    /// For any non-empty SelectionState, after clearing, the SelectionState SHALL be empty.
    #[test]
    fn prop_selection_clear_empties(ids in arb_entity_ids(1, 20)) {
        let mut selection = SelectionState::new();
        for id in &ids {
            selection.add(*id);
        }
        prop_assert!(!selection.is_empty());

        selection.clear();

        prop_assert!(selection.is_empty());
        prop_assert_eq!(selection.count(), 0);
    }

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any entity ID removed from SelectionState, the ID SHALL NOT be in the selection.
    #[test]
    fn prop_selection_remove_removes(id in arb_entity_id()) {
        let mut selection = SelectionState::new();
        selection.add(id);

        selection.remove(&id);

        prop_assert!(!selection.contains(&id));
        prop_assert!(selection.is_empty());
    }

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any entity ID toggled twice, the selection state SHALL return to original.
    #[test]
    fn prop_selection_toggle_twice_restores(id in arb_entity_id()) {
        let mut selection = SelectionState::new();
        let initial_contains = selection.contains(&id);

        selection.toggle(id);
        selection.toggle(id);

        prop_assert_eq!(selection.contains(&id), initial_contains);
    }

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any entity ID toggled once, the selection state SHALL be inverted.
    #[test]
    fn prop_selection_toggle_inverts(id in arb_entity_id()) {
        let mut selection = SelectionState::new();
        let initial_contains = selection.contains(&id);

        selection.toggle(id);

        prop_assert_eq!(selection.contains(&id), !initial_contains);
    }

    /// **Feature: architecture-refactoring, Property 18: SelectionState Serialization Round-Trip**
    /// **Validates: Requirements 9.1, 9.2, 9.3, 9.4**
    ///
    /// For any SelectionState, serializing to JSON then deserializing SHALL produce
    /// an equivalent SelectionState with all entity IDs and mode preserved.
    #[test]
    fn prop_selection_json_roundtrip(ids in arb_entity_ids(0, 20), mode in arb_selection_mode()) {
        let mut selection = SelectionState::new();
        selection.set_mode(mode);
        for id in &ids {
            selection.add(*id);
        }

        let json = selection.to_json().unwrap();
        let restored = SelectionState::from_json(&json).unwrap();

        prop_assert_eq!(restored.count(), selection.count());
        prop_assert_eq!(restored.mode(), selection.mode());
        for id in selection.selected_ids() {
            prop_assert!(restored.contains(id));
        }
    }

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any SelectionState, adding an already-selected ID SHALL not change the count.
    #[test]
    fn prop_selection_add_idempotent(id in arb_entity_id()) {
        let mut selection = SelectionState::new();
        selection.add(id);
        let count_after_first = selection.count();

        selection.add(id);

        prop_assert_eq!(selection.count(), count_after_first);
    }

    /// **Feature: architecture-refactoring, Property 3: Selection Persistence**
    /// **Validates: Requirements 2.1**
    ///
    /// For any SelectionState, the count SHALL equal the number of unique IDs added.
    #[test]
    fn prop_selection_count_equals_unique_ids(ids in arb_entity_ids(1, 20)) {
        let mut selection = SelectionState::new();
        let unique_ids: std::collections::HashSet<_> = ids.iter().copied().collect();

        for id in &ids {
            selection.add(*id);
        }

        prop_assert_eq!(selection.count(), unique_ids.len());
    }
}

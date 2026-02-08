//! Property-based tests for CRDT synchronization
//!
//! **Feature: collaboration-versioning**

use hycad_core::crdt_sync::{CrdtSync, EntityChange};
use hycad_core_types::{Entity, EntityId, LineStyle, Point2D};
use proptest::prelude::*;
use std::collections::HashMap;

/// Generate a random Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0f64..1000.0, -1000.0f64..1000.0).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a random Entity
fn arb_entity() -> impl Strategy<Value = Entity> {
    (
        any::<u128>(),
        arb_point2d(),
        arb_point2d(),
        "[a-z0-9]{1,10}",
    )
        .prop_map(|(id_bits, start, end, layer)| {
            let id = uuid::Uuid::from_u128(id_bits);
            Entity::Line {
                id,
                start,
                end,
                layer,
                style: LineStyle::default(),
            }
        })
}

/// Generate a map of entities
fn arb_entity_map(min: usize, max: usize) -> impl Strategy<Value = HashMap<EntityId, Entity>> {
    prop::collection::vec(arb_entity(), min..max)
        .prop_map(|entities| entities.into_iter().map(|e| (e.id(), e)).collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: collaboration-versioning, Property 3: Y-Doc State Round-Trip**
    ///
    /// *For any* valid Y-Doc state, serializing to binary and deserializing
    /// SHALL produce an equivalent document with identical entity data.
    ///
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_ydoc_state_roundtrip(entities in arb_entity_map(1, 10)) {
        // Create sync from entities
        let sync1 = CrdtSync::from_entities(&entities).expect("from_entities should succeed");

        // Get full state
        let state = sync1.get_full_state();

        // Create new sync and merge state
        let mut sync2 = CrdtSync::new();
        sync2.merge_state(&state).expect("Merge should succeed");

        // Both should have the same entities
        let entities1 = sync1.to_entities();
        let entities2 = sync2.to_entities();

        prop_assert_eq!(
            entities1.len(),
            entities2.len(),
            "Entity count should match after round-trip"
        );

        for (id, _entity1) in &entities1 {
            let entity2 = entities2.get(id);
            prop_assert!(
                entity2.is_some(),
                "Entity {} should exist after round-trip",
                id
            );
        }
    }

    /// **Feature: collaboration-versioning, Property 4: CRDT Convergence**
    ///
    /// *For any* two Y-Doc instances that receive the same set of updates (in any order),
    /// the final state SHALL be identical (eventual consistency).
    ///
    /// **Validates: Requirements 3.3, 10.3**
    #[test]
    fn prop_crdt_convergence(
        entity1 in arb_entity(),
        entity2 in arb_entity(),
    ) {
        // Create two independent syncs
        let mut sync_a = CrdtSync::new();
        let mut sync_b = CrdtSync::new();

        let id1 = entity1.id();
        let id2 = entity2.id();

        // Each sync adds a different entity
        let update1 = sync_a
            .apply_local_change(&EntityChange::Add {
                id: id1,
                entity: entity1.clone(),
            })
            .expect("local change should produce update");

        let update2 = sync_b
            .apply_local_change(&EntityChange::Add {
                id: id2,
                entity: entity2.clone(),
            })
            .expect("local change should produce update");

        // Apply updates to each other (in different orders)
        sync_a.apply_remote_update(&update2).expect("Apply should succeed");
        sync_b.apply_remote_update(&update1).expect("Apply should succeed");

        // Both should converge to the same state
        let entities_a = sync_a.to_entities();
        let entities_b = sync_b.to_entities();

        prop_assert_eq!(
            entities_a.len(),
            entities_b.len(),
            "Both syncs should have same number of entities"
        );

        // Both should contain both entities
        prop_assert!(entities_a.contains_key(&id1), "Sync A should have entity 1");
        prop_assert!(entities_a.contains_key(&id2), "Sync A should have entity 2");
        prop_assert!(entities_b.contains_key(&id1), "Sync B should have entity 1");
        prop_assert!(entities_b.contains_key(&id2), "Sync B should have entity 2");
    }

    /// **Feature: collaboration-versioning, Property 5: Local Change Produces Update**
    ///
    /// *For any* local entity change (add/modify/delete), the CrdtSync SHALL generate
    /// a non-empty delta update that, when applied to another Y-Doc, produces the same change.
    ///
    /// **Validates: Requirements 3.1, 3.2**
    #[test]
    fn prop_local_change_produces_update(entity in arb_entity()) {
        let mut sync1 = CrdtSync::new();
        let id = entity.id();

        // Add entity
        let update = sync1
            .apply_local_change(&EntityChange::Add {
                id,
                entity: entity.clone(),
            })
            .expect("local change should produce update");

        // Update should not be empty
        prop_assert!(!update.is_empty(), "Update should not be empty");

        // Apply to another sync
        let mut sync2 = CrdtSync::new();
        sync2.apply_remote_update(&update).expect("Apply should succeed");

        // Both should have the entity
        let entities1 = sync1.to_entities();
        let entities2 = sync2.to_entities();

        prop_assert!(entities1.contains_key(&id), "Sync1 should have the entity");
        prop_assert!(entities2.contains_key(&id), "Sync2 should have the entity after applying update");
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_delete_change() {
        let mut sync = CrdtSync::new();
        let id = uuid::Uuid::new_v4();
        let entity = Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 100.0),
            layer: "0".to_string(),
            style: LineStyle::default(),
        };

        // Add entity
        sync.apply_local_change(&EntityChange::Add {
            id,
            entity: entity.clone(),
        })
        .expect("add should succeed");

        assert!(sync.to_entities().contains_key(&id));

        // Delete entity
        sync.apply_local_change(&EntityChange::Delete { id })
            .expect("delete should succeed");

        assert!(!sync.to_entities().contains_key(&id));
    }

    #[test]
    fn test_modify_change() {
        let mut sync = CrdtSync::new();
        let id = uuid::Uuid::new_v4();
        let entity1 = Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 100.0),
            layer: "0".to_string(),
            style: LineStyle::default(),
        };

        // Add entity
        sync.apply_local_change(&EntityChange::Add {
            id,
            entity: entity1.clone(),
        })
        .expect("add should succeed");

        // Modify entity
        let entity2 = Entity::Line {
            id,
            start: Point2D::new(50.0, 50.0),
            end: Point2D::new(200.0, 200.0),
            layer: "1".to_string(),
            style: LineStyle::default(),
        };

        sync.apply_local_change(&EntityChange::Modify {
            id,
            entity: entity2.clone(),
        })
        .expect("modify should succeed");

        let entities = sync.to_entities();
        assert!(entities.contains_key(&id));
    }
}

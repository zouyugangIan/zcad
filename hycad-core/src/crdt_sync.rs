//! CRDT synchronization module for real-time collaboration
//!
//! Uses yrs (Yjs Rust port) for conflict-free replicated data types.

use hycad_core_types::{Entity, EntityId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, Map, MapRef, ReadTxn, Transact, Update, WriteTxn};

/// Entity change types for CRDT synchronization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EntityChange {
    Add { id: EntityId, entity: Entity },
    Modify { id: EntityId, entity: Entity },
    Delete { id: EntityId },
}

/// CRDT synchronization manager
pub struct CrdtSync {
    /// The Y-Doc containing all collaborative data
    doc: Doc,
}

impl CrdtSync {
    /// Create a new CrdtSync instance
    pub fn new() -> Self {
        Self { doc: Doc::new() }
    }

    /// Apply a local entity change and return the delta update.
    ///
    /// New writes use rkyv bytes in `Any::Buffer`.
    /// Reads remain backward-compatible with historical JSON payloads.
    pub fn apply_local_change(&mut self, change: &EntityChange) -> Result<Vec<u8>, CrdtError> {
        let mut txn = self.doc.transact_mut();
        let entities: MapRef = txn.get_or_insert_map("entities");

        match change {
            EntityChange::Add { id, entity } | EntityChange::Modify { id, entity } => {
                let entity_any = Self::serialize_entity_to_any(entity)?;
                entities.insert(&mut txn, id.to_string(), entity_any);
            }
            EntityChange::Delete { id } => {
                entities.remove(&mut txn, &id.to_string());
            }
        }

        // Get the update delta
        Ok(txn.encode_update_v1())
    }

    /// Apply a remote update to the local Y-Doc
    pub fn apply_remote_update(
        &mut self,
        update_data: &[u8],
    ) -> Result<Vec<EntityChange>, CrdtError> {
        let before = self.to_entities();
        let update = Update::decode_v1(update_data).map_err(|_| CrdtError::InvalidUpdate)?;

        let mut txn = self.doc.transact_mut();
        txn.apply_update(update);
        drop(txn);

        let after = self.to_entities();
        let mut changes = Vec::new();

        for (id, entity) in &after {
            match before.get(id) {
                None => changes.push(EntityChange::Add {
                    id: *id,
                    entity: entity.clone(),
                }),
                Some(previous) if previous != entity => changes.push(EntityChange::Modify {
                    id: *id,
                    entity: entity.clone(),
                }),
                _ => {}
            }
        }

        for id in before.keys() {
            if !after.contains_key(id) {
                changes.push(EntityChange::Delete { id: *id });
            }
        }

        changes.sort_by_key(|change| match change {
            EntityChange::Add { id, .. }
            | EntityChange::Modify { id, .. }
            | EntityChange::Delete { id } => id.to_string(),
        });

        Ok(changes)
    }

    /// Get the full state of the Y-Doc
    pub fn get_full_state(&self) -> Vec<u8> {
        let txn = self.doc.transact();
        txn.encode_state_as_update_v1(&yrs::StateVector::default())
    }

    /// Merge a full state into this Y-Doc
    pub fn merge_state(&mut self, state: &[u8]) -> Result<(), CrdtError> {
        let update = Update::decode_v1(state).map_err(|_| CrdtError::InvalidUpdate)?;
        let mut txn = self.doc.transact_mut();
        txn.apply_update(update);
        Ok(())
    }

    /// Get the state vector for sync protocol
    pub fn get_state_vector(&self) -> Vec<u8> {
        let txn = self.doc.transact();
        txn.state_vector().encode_v1()
    }

    /// Convert Y-Doc to a map of entities
    pub fn to_entities(&self) -> HashMap<EntityId, Entity> {
        let txn = self.doc.transact();
        let mut result = HashMap::new();

        if let Some(entities) = txn.get_map("entities") {
            for (key, value) in entities.iter(&txn) {
                if let Ok(id) = key.parse::<EntityId>() {
                    match value {
                        // New format: rkyv-encoded bytes
                        yrs::Value::Any(yrs::Any::Buffer(bytes)) => {
                            if let Ok(entity) = Self::deserialize_entity_from_bytes(bytes.as_ref())
                            {
                                result.insert(id, entity);
                            }
                        }
                        // Historical format: JSON (backward compatibility)
                        yrs::Value::Any(yrs::Any::String(json)) => {
                            // #[allow(json_in_hot_path)] Temporary fallback for rolling migration.
                            if let Ok(entity) = serde_json::from_str::<Entity>(json.as_ref()) {
                                result.insert(id, entity);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        result
    }

    /// Initialize Y-Doc from a map of entities
    pub fn from_entities(entities: &HashMap<EntityId, Entity>) -> Result<Self, CrdtError> {
        let sync = Self::new();
        {
            let mut txn = sync.doc.transact_mut();
            let entities_map: MapRef = txn.get_or_insert_map("entities");

            for (id, entity) in entities {
                let entity_any = Self::serialize_entity_to_any(entity)?;
                entities_map.insert(&mut txn, id.to_string(), entity_any);
            }
        } // txn dropped here

        Ok(sync)
    }

    fn serialize_entity_to_any(entity: &Entity) -> Result<yrs::Any, CrdtError> {
        let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(entity)
            .map_err(|e| CrdtError::SerializationError(e.to_string()))?;
        Ok(yrs::Any::Buffer(bytes.to_vec().into()))
    }

    fn deserialize_entity_from_bytes(bytes: &[u8]) -> Result<Entity, CrdtError> {
        fn deserialize_checked(input: &[u8]) -> Result<Entity, CrdtError> {
            rkyv::from_bytes::<Entity, rkyv::rancor::Error>(input)
                .map_err(|e| CrdtError::SerializationError(e.to_string()))
        }

        let required_alignment = std::mem::align_of::<rkyv::Archived<Entity>>();
        let ptr_alignment = (bytes.as_ptr() as usize) % required_alignment;

        if ptr_alignment == 0 {
            match deserialize_checked(bytes) {
                Ok(value) => return Ok(value),
                Err(CrdtError::SerializationError(msg))
                    if msg.contains("underaligned") || msg.contains("unaligned") =>
                {
                    // Payload may still contain stricter member alignment requirements.
                    // Retry using AlignedVec for robust validation.
                }
                Err(err) => return Err(err),
            }
        }

        let mut aligned: rkyv::util::AlignedVec =
            rkyv::util::AlignedVec::with_capacity(bytes.len());
        aligned.extend_from_slice(bytes);
        deserialize_checked(aligned.as_slice())
    }
}

impl Default for CrdtSync {
    fn default() -> Self {
        Self::new()
    }
}

/// CRDT synchronization errors
#[derive(Debug, thiserror::Error)]
pub enum CrdtError {
    #[error("Invalid update data")]
    InvalidUpdate,
    #[error("Serialization error: {0}")]
    SerializationError(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{Entity, LineStyle, Point2D};

    fn create_test_entity(id: EntityId) -> Entity {
        Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 100.0),
            layer: "0".to_string(),
            style: LineStyle::default(),
        }
    }

    #[test]
    fn test_local_change_produces_update() {
        let mut sync = CrdtSync::new();
        let id = uuid::Uuid::new_v4();
        let entity = create_test_entity(id);

        let change = EntityChange::Add {
            id,
            entity: entity.clone(),
        };

        let update = sync.apply_local_change(&change).unwrap();

        // Update should not be empty
        assert!(!update.is_empty());
    }

    #[test]
    fn test_state_roundtrip() {
        let mut sync1 = CrdtSync::new();
        let id = uuid::Uuid::new_v4();
        let entity = create_test_entity(id);

        // Add entity to sync1
        let change = EntityChange::Add {
            id,
            entity: entity.clone(),
        };
        sync1.apply_local_change(&change).unwrap();

        // Get full state
        let state = sync1.get_full_state();

        // Create new sync and merge state
        let mut sync2 = CrdtSync::new();
        sync2.merge_state(&state).unwrap();

        // Both should have the same entities
        let entities1 = sync1.to_entities();
        let entities2 = sync2.to_entities();

        assert_eq!(entities1.len(), entities2.len());
        assert!(entities1.contains_key(&id));
        assert!(entities2.contains_key(&id));
    }

    #[test]
    fn test_crdt_convergence() {
        // Create two independent syncs
        let mut sync1 = CrdtSync::new();
        let mut sync2 = CrdtSync::new();

        let id1 = uuid::Uuid::new_v4();
        let id2 = uuid::Uuid::new_v4();

        let entity1 = create_test_entity(id1);
        let entity2 = create_test_entity(id2);

        // Each sync adds a different entity
        let update1 = sync1
            .apply_local_change(&EntityChange::Add {
                id: id1,
                entity: entity1.clone(),
            })
            .unwrap();

        let update2 = sync2
            .apply_local_change(&EntityChange::Add {
                id: id2,
                entity: entity2.clone(),
            })
            .unwrap();

        // Apply updates to each other
        sync1.apply_remote_update(&update2).unwrap();
        sync2.apply_remote_update(&update1).unwrap();

        // Both should converge to the same state
        let entities1 = sync1.to_entities();
        let entities2 = sync2.to_entities();

        assert_eq!(entities1.len(), 2);
        assert_eq!(entities2.len(), 2);
        assert!(entities1.contains_key(&id1));
        assert!(entities1.contains_key(&id2));
        assert!(entities2.contains_key(&id1));
        assert!(entities2.contains_key(&id2));
    }

    #[test]
    fn test_from_entities() {
        let mut entities = HashMap::new();
        let id1 = uuid::Uuid::new_v4();
        let id2 = uuid::Uuid::new_v4();

        entities.insert(id1, create_test_entity(id1));
        entities.insert(id2, create_test_entity(id2));

        let sync = CrdtSync::from_entities(&entities).unwrap();
        let recovered = sync.to_entities();

        assert_eq!(recovered.len(), 2);
        assert!(recovered.contains_key(&id1));
        assert!(recovered.contains_key(&id2));
    }

    #[test]
    fn test_backward_compat_reads_historical_json_entities() {
        let sync = CrdtSync::new();
        let mut txn = sync.doc.transact_mut();
        let entities_map: MapRef = txn.get_or_insert_map("entities");

        let id = uuid::Uuid::new_v4();
        let entity = create_test_entity(id);
        // #[allow(json_in_hot_path)] Test-only historical payload simulation.
        let payload = serde_json::to_string(&entity).unwrap();

        entities_map.insert(&mut txn, id.to_string(), payload);
        drop(txn);

        let entities = sync.to_entities();
        assert_eq!(entities.len(), 1);
        assert!(entities.contains_key(&id));
    }

    #[test]
    fn test_mixed_format_read_support() {
        let mut sync = CrdtSync::new();

        // New format write (rkyv buffer)
        let id_new = uuid::Uuid::new_v4();
        let entity_new = create_test_entity(id_new);
        sync.apply_local_change(&EntityChange::Add {
            id: id_new,
            entity: entity_new,
        })
        .unwrap();

        // Historical format write (json string)
        let id_historical = uuid::Uuid::new_v4();
        let entity_historical = create_test_entity(id_historical);
        // #[allow(json_in_hot_path)] Test-only mixed format simulation.
        let payload = serde_json::to_string(&entity_historical).unwrap();
        let mut txn = sync.doc.transact_mut();
        let entities_map: MapRef = txn.get_or_insert_map("entities");
        entities_map.insert(&mut txn, id_historical.to_string(), payload);
        drop(txn);

        let entities = sync.to_entities();
        assert!(entities.contains_key(&id_new));
        assert!(entities.contains_key(&id_historical));
    }

    #[test]
    fn test_from_entities_writes_rkyv_buffer() {
        let id = uuid::Uuid::new_v4();
        let mut source = HashMap::new();
        source.insert(id, create_test_entity(id));

        let sync = CrdtSync::from_entities(&source).unwrap();
        let txn = sync.doc.transact();
        let entities_map = txn.get_map("entities").unwrap();
        let value = entities_map.get(&txn, &id.to_string()).unwrap();

        match value {
            yrs::Value::Any(yrs::Any::Buffer(_)) => {}
            other => panic!("expected Any::Buffer, got {other:?}"),
        }
    }

    #[test]
    fn test_apply_remote_update_returns_entity_changes() {
        let mut source = CrdtSync::new();
        let mut target = CrdtSync::new();

        let id_add = uuid::Uuid::new_v4();
        let add_entity = create_test_entity(id_add);
        let add_update = source
            .apply_local_change(&EntityChange::Add {
                id: id_add,
                entity: add_entity,
            })
            .unwrap();

        let add_changes = target.apply_remote_update(&add_update).unwrap();
        assert!(
            add_changes
                .iter()
                .any(|change| matches!(change, EntityChange::Add { id, .. } if *id == id_add))
        );

        let id_delete = uuid::Uuid::new_v4();
        let delete_entity = create_test_entity(id_delete);
        let add_second = source
            .apply_local_change(&EntityChange::Add {
                id: id_delete,
                entity: delete_entity,
            })
            .unwrap();
        target.apply_remote_update(&add_second).unwrap();

        let mut modified = create_test_entity(id_add);
        if let Entity::Line { end, .. } = &mut modified {
            *end = Point2D::new(500.0, 250.0);
        }
        let modify_update = source
            .apply_local_change(&EntityChange::Modify {
                id: id_add,
                entity: modified,
            })
            .unwrap();
        let modify_changes = target.apply_remote_update(&modify_update).unwrap();
        assert!(
            modify_changes
                .iter()
                .any(|change| matches!(change, EntityChange::Modify { id, .. } if *id == id_add))
        );

        let delete_update = source
            .apply_local_change(&EntityChange::Delete { id: id_delete })
            .unwrap();
        let delete_changes = target.apply_remote_update(&delete_update).unwrap();
        assert!(
            delete_changes
                .iter()
                .any(|change| matches!(change, EntityChange::Delete { id } if *id == id_delete))
        );
    }

    #[test]
    fn test_apply_remote_update_is_idempotent_on_replay() {
        let mut source = CrdtSync::new();
        let mut target = CrdtSync::new();

        let id = uuid::Uuid::new_v4();
        let update = source
            .apply_local_change(&EntityChange::Add {
                id,
                entity: create_test_entity(id),
            })
            .unwrap();

        let first = target.apply_remote_update(&update).unwrap();
        assert!(!first.is_empty());

        let replay = target.apply_remote_update(&update).unwrap();
        assert!(replay.is_empty());
    }
}

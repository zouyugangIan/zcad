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

    /// Apply a local entity change and return the delta update
    pub fn apply_local_change(&mut self, change: &EntityChange) -> Vec<u8> {
        let mut txn = self.doc.transact_mut();
        let entities: MapRef = txn.get_or_insert_map("entities");

        match change {
            EntityChange::Add { id, entity } | EntityChange::Modify { id, entity } => {
                let entity_json = serde_json::to_string(entity).unwrap_or_default();
                entities.insert(&mut txn, id.to_string(), entity_json);
            }
            EntityChange::Delete { id } => {
                entities.remove(&mut txn, &id.to_string());
            }
        }

        // Get the update delta
        txn.encode_update_v1()
    }

    /// Apply a remote update to the local Y-Doc
    pub fn apply_remote_update(&mut self, update_data: &[u8]) -> Result<Vec<EntityChange>, CrdtError> {
        let update = Update::decode_v1(update_data).map_err(|_| CrdtError::InvalidUpdate)?;
        
        let mut txn = self.doc.transact_mut();
        txn.apply_update(update);
        
        // For now, return empty changes - in a full implementation,
        // we would track what changed and return the specific changes
        Ok(vec![])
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
                    if let yrs::Value::Any(yrs::Any::String(json)) = value {
                        if let Ok(entity) = serde_json::from_str::<Entity>(json.as_ref()) {
                            result.insert(id, entity);
                        }
                    }
                }
            }
        }

        result
    }

    /// Initialize Y-Doc from a map of entities
    pub fn from_entities(entities: &HashMap<EntityId, Entity>) -> Self {
        let sync = Self::new();
        {
            let mut txn = sync.doc.transact_mut();
            let entities_map: MapRef = txn.get_or_insert_map("entities");

            for (id, entity) in entities {
                if let Ok(json) = serde_json::to_string(entity) {
                    entities_map.insert(&mut txn, id.to_string(), json);
                }
            }
        } // txn dropped here

        sync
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
    use hycad_core_types::{Entity, Point2D, LineStyle};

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

        let update = sync.apply_local_change(&change);
        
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
        sync1.apply_local_change(&change);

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
        let update1 = sync1.apply_local_change(&EntityChange::Add {
            id: id1,
            entity: entity1.clone(),
        });

        let update2 = sync2.apply_local_change(&EntityChange::Add {
            id: id2,
            entity: entity2.clone(),
        });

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

        let sync = CrdtSync::from_entities(&entities);
        let recovered = sync.to_entities();

        assert_eq!(recovered.len(), 2);
        assert!(recovered.contains_key(&id1));
        assert!(recovered.contains_key(&id2));
    }
}

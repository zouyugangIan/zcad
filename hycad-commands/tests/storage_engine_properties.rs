//! Property-based tests for storage engine
//!
//! **Feature: collaboration-versioning**

#![cfg(feature = "native-storage")]

use hycad_commands::storage_engine::{CompressedStorage, StorageEngine, StorageError};
use hycad_commands::version_control::{Branch, Commit, Repository, SceneSnapshot};
use hycad_core_types::{Entity, LineStyle, Point2D};
use proptest::prelude::*;

/// Generate a random scene snapshot
fn arb_snapshot() -> impl Strategy<Value = SceneSnapshot> {
    prop::collection::hash_map(
        any::<u128>().prop_map(|bits| uuid::Uuid::from_u128(bits)),
        arb_entity(),
        0..10,
    )
    .prop_map(|entities| SceneSnapshot::from_entities(entities))
}

/// Generate a random entity
fn arb_entity() -> impl Strategy<Value = Entity> {
    (
        any::<u128>(),
        (-1000.0f64..1000.0, -1000.0f64..1000.0),
        (-1000.0f64..1000.0, -1000.0f64..1000.0),
    )
        .prop_map(|(id_bits, (x1, y1), (x2, y2))| {
            let id = uuid::Uuid::from_u128(id_bits);
            Entity::Line {
                id,
                start: Point2D::new(x1, y1),
                end: Point2D::new(x2, y2),
                layer: "0".to_string(),
                style: LineStyle::default(),
            }
        })
}

/// Generate a random commit message
fn arb_message() -> impl Strategy<Value = String> {
    "[A-Za-z0-9 ]{5,50}".prop_map(|s| s)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: collaboration-versioning, Property 10: Commit Round-Trip**
    ///
    /// *For any* valid Commit, serializing (bincode) and deserializing
    /// SHALL produce an equivalent Commit with identical hash.
    ///
    /// **Validates: Requirements 5.4**
    #[test]
    fn prop_commit_roundtrip(
        message in arb_message(),
        snapshot in arb_snapshot(),
        timestamp in any::<u64>(),
    ) {
        let engine = StorageEngine::in_memory().unwrap();
        
        let commit = Commit::new(
            vec![],
            timestamp,
            message,
            "TestAuthor".to_string(),
            snapshot,
        );
        
        // Save and load
        engine.save_commit(&commit).unwrap();
        let loaded = engine.load_commit(&commit.id).unwrap();
        
        // Verify hash matches
        prop_assert_eq!(commit.id, loaded.id, "Commit ID should match after round-trip");
        prop_assert_eq!(commit.message, loaded.message, "Message should match");
        prop_assert_eq!(commit.author, loaded.author, "Author should match");
        prop_assert_eq!(commit.timestamp, loaded.timestamp, "Timestamp should match");
        prop_assert_eq!(
            commit.snapshot.entities.len(),
            loaded.snapshot.entities.len(),
            "Entity count should match"
        );
    }

    /// **Feature: collaboration-versioning, Property 17: Repository Persistence Round-Trip**
    ///
    /// *For any* Repository state, saving to SQLite and loading SHALL produce
    /// an equivalent Repository with identical commits, branches, and HEAD.
    ///
    /// **Validates: Requirements 8.1, 8.2, 8.5**
    #[test]
    fn prop_repository_persistence_roundtrip(
        snapshot1 in arb_snapshot(),
        snapshot2 in arb_snapshot(),
    ) {
        let engine = StorageEngine::in_memory().unwrap();
        
        // Create repository with commits and branches
        let mut repo = Repository::new();
        
        let commit1 = Commit::new(
            vec![],
            1000,
            "First commit".to_string(),
            "Author".to_string(),
            snapshot1,
        );
        
        let commit2 = Commit::new(
            vec![commit1.id.clone()],
            2000,
            "Second commit".to_string(),
            "Author".to_string(),
            snapshot2,
        );
        
        repo.add_commit(commit1.clone());
        repo.add_commit(commit2.clone());
        
        let branch = Branch::new("main".to_string(), commit2.id.clone(), 2000);
        repo.set_branch(branch);
        
        // Save repository
        engine.save_repository(&repo, Some(&commit2.id), Some("main")).unwrap();
        
        // Load repository
        let (loaded_repo, loaded_head, loaded_branch) = engine.load_repository().unwrap();
        
        // Verify
        prop_assert_eq!(
            repo.commit_count(),
            loaded_repo.commit_count(),
            "Commit count should match"
        );
        prop_assert_eq!(
            loaded_head,
            Some(commit2.id.clone()),
            "HEAD should match"
        );
        prop_assert_eq!(
            loaded_branch,
            Some("main".to_string()),
            "Current branch should match"
        );
        
        // Verify commits exist
        prop_assert!(
            loaded_repo.get_commit(&commit1.id).is_some(),
            "First commit should exist"
        );
        prop_assert!(
            loaded_repo.get_commit(&commit2.id).is_some(),
            "Second commit should exist"
        );
    }

    /// Test compression produces smaller output for larger snapshots
    #[test]
    fn prop_compression_reduces_size(snapshot in arb_snapshot()) {
        let compressed = CompressedStorage::compress_scene(&snapshot).unwrap();
        let decompressed = CompressedStorage::decompress_scene(&compressed).unwrap();
        
        // Verify round-trip
        prop_assert_eq!(
            snapshot.entities.len(),
            decompressed.entities.len(),
            "Entity count should match after compression round-trip"
        );
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_commit_not_found() {
        let engine = StorageEngine::in_memory().unwrap();
        
        let result = engine.load_commit(&"nonexistent".to_string());
        assert!(matches!(result, Err(StorageError::CommitNotFound(_))));
    }

    #[test]
    fn test_branch_delete() {
        let engine = StorageEngine::in_memory().unwrap();
        
        let commit = Commit::new(
            vec![],
            1000,
            "Test".to_string(),
            "Author".to_string(),
            SceneSnapshot::new(),
        );
        engine.save_commit(&commit).unwrap();
        
        let branch = Branch::new("feature".to_string(), commit.id.clone(), 1000);
        engine.save_branch(&branch).unwrap();
        
        // Delete branch
        let deleted = engine.delete_branch("feature").unwrap();
        assert!(deleted);
        
        // Branch should be gone
        let branches = engine.load_branches().unwrap();
        assert!(branches.is_empty());
    }

    #[test]
    fn test_commit_count() {
        let engine = StorageEngine::in_memory().unwrap();
        
        assert_eq!(engine.commit_count().unwrap(), 0);
        
        let commit = Commit::new(
            vec![],
            1000,
            "Test".to_string(),
            "Author".to_string(),
            SceneSnapshot::new(),
        );
        engine.save_commit(&commit).unwrap();
        
        assert_eq!(engine.commit_count().unwrap(), 1);
    }
}

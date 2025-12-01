//! Storage engine for version control persistence
//!
//! Uses SQLite with Zstd compression for efficient storage.
//! This module is only available with the `native-storage` feature.

#![cfg(feature = "native-storage")]

use crate::version_control::{Branch, Commit, CommitId, Repository, SceneSnapshot};
use rusqlite::{params, Connection};
use std::path::Path;

/// Storage engine errors
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    SqliteError(#[from] rusqlite::Error),
    #[error("Serialization error: {0}")]
    SerializationError(String),
    #[error("Compression error: {0}")]
    CompressionError(String),
    #[error("Decompression error: {0}")]
    DecompressionError(String),
    #[error("Commit not found: {0}")]
    CommitNotFound(CommitId),
    #[error("Database corrupted: {0}")]
    DatabaseCorrupted(String),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Compressed storage utilities
pub struct CompressedStorage;

impl CompressedStorage {
    /// Compress scene snapshot using Zstd
    pub fn compress_scene(scene: &SceneSnapshot) -> Result<Vec<u8>, StorageError> {
        let serialized = bincode::serialize(scene)
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        
        zstd::encode_all(&serialized[..], 3)
            .map_err(|e| StorageError::CompressionError(e.to_string()))
    }

    /// Decompress scene snapshot
    pub fn decompress_scene(data: &[u8]) -> Result<SceneSnapshot, StorageError> {
        let decompressed = zstd::decode_all(data)
            .map_err(|e| StorageError::DecompressionError(e.to_string()))?;
        
        bincode::deserialize(&decompressed)
            .map_err(|e| StorageError::SerializationError(e.to_string()))
    }
}

/// SQLite storage engine for version control
pub struct StorageEngine {
    conn: Connection,
}

impl StorageEngine {
    /// Open or create a storage database
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let conn = Connection::open(path)?;
        let engine = Self { conn };
        engine.initialize_schema()?;
        Ok(engine)
    }

    /// Create an in-memory database (for testing)
    pub fn in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        let engine = Self { conn };
        engine.initialize_schema()?;
        Ok(engine)
    }

    /// Initialize database schema
    fn initialize_schema(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            r#"
            -- Commits table
            CREATE TABLE IF NOT EXISTS commits (
                id TEXT PRIMARY KEY,
                parent_ids TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                message TEXT NOT NULL,
                author TEXT NOT NULL,
                snapshot_compressed BLOB NOT NULL,
                uncompressed_size INTEGER,
                entity_count INTEGER
            );

            -- Branches table
            CREATE TABLE IF NOT EXISTS branches (
                name TEXT PRIMARY KEY,
                commit_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                FOREIGN KEY (commit_id) REFERENCES commits(id)
            );

            -- Refs table (HEAD, etc.)
            CREATE TABLE IF NOT EXISTS refs (
                name TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            -- Tags table
            CREATE TABLE IF NOT EXISTS tags (
                name TEXT PRIMARY KEY,
                commit_id TEXT NOT NULL,
                message TEXT,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (commit_id) REFERENCES commits(id)
            );

            -- Indexes
            CREATE INDEX IF NOT EXISTS idx_commits_timestamp ON commits(timestamp DESC);
            CREATE INDEX IF NOT EXISTS idx_branches_updated ON branches(updated_at DESC);
            "#,
        )?;
        Ok(())
    }

    /// Save a commit to the database
    pub fn save_commit(&self, commit: &Commit) -> Result<(), StorageError> {
        let parent_ids_json = serde_json::to_string(&commit.parent_ids)
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        
        let compressed = CompressedStorage::compress_scene(&commit.snapshot)?;
        let entity_count = commit.snapshot.entities.len() as i64;

        self.conn.execute(
            r#"
            INSERT OR REPLACE INTO commits 
            (id, parent_ids, timestamp, message, author, snapshot_compressed, uncompressed_size, entity_count)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                commit.id,
                parent_ids_json,
                commit.timestamp as i64,
                commit.message,
                commit.author,
                compressed,
                compressed.len() as i64,
                entity_count,
            ],
        )?;
        Ok(())
    }

    /// Load a commit from the database
    pub fn load_commit(&self, id: &CommitId) -> Result<Commit, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, parent_ids, timestamp, message, author, snapshot_compressed FROM commits WHERE id = ?1"
        )?;

        let commit = stmt.query_row(params![id], |row| {
            let id: String = row.get(0)?;
            let parent_ids_json: String = row.get(1)?;
            let timestamp: i64 = row.get(2)?;
            let message: String = row.get(3)?;
            let author: String = row.get(4)?;
            let compressed: Vec<u8> = row.get(5)?;

            Ok((id, parent_ids_json, timestamp, message, author, compressed))
        }).map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => StorageError::CommitNotFound(id.clone()),
            other => StorageError::SqliteError(other),
        })?;

        let parent_ids: Vec<CommitId> = serde_json::from_str(&commit.1)
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        
        let snapshot = CompressedStorage::decompress_scene(&commit.5)?;

        Ok(Commit {
            id: commit.0,
            parent_ids,
            timestamp: commit.2 as u64,
            message: commit.3,
            author: commit.4,
            snapshot,
        })
    }

    /// Save a branch to the database
    pub fn save_branch(&self, branch: &Branch) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT OR REPLACE INTO branches (name, commit_id, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4)
            "#,
            params![
                branch.name,
                branch.commit_id,
                branch.created_at as i64,
                branch.updated_at as i64,
            ],
        )?;
        Ok(())
    }

    /// Load all branches from the database
    pub fn load_branches(&self) -> Result<Vec<Branch>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT name, commit_id, created_at, updated_at FROM branches"
        )?;

        let branches = stmt.query_map([], |row| {
            Ok(Branch {
                name: row.get(0)?,
                commit_id: row.get(1)?,
                created_at: row.get::<_, i64>(2)? as u64,
                updated_at: row.get::<_, i64>(3)? as u64,
            })
        })?;

        branches.collect::<Result<Vec<_>, _>>().map_err(StorageError::from)
    }

    /// Delete a branch from the database
    pub fn delete_branch(&self, name: &str) -> Result<bool, StorageError> {
        let rows = self.conn.execute(
            "DELETE FROM branches WHERE name = ?1",
            params![name],
        )?;
        Ok(rows > 0)
    }

    /// Save HEAD reference
    pub fn save_head(&self, commit_id: &CommitId) -> Result<(), StorageError> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        self.conn.execute(
            r#"
            INSERT OR REPLACE INTO refs (name, value, updated_at)
            VALUES ('HEAD', ?1, ?2)
            "#,
            params![commit_id, timestamp],
        )?;
        Ok(())
    }

    /// Load HEAD reference
    pub fn load_head(&self) -> Result<Option<CommitId>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT value FROM refs WHERE name = 'HEAD'"
        )?;

        match stmt.query_row([], |row| row.get(0)) {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(StorageError::SqliteError(e)),
        }
    }

    /// Save current branch reference
    pub fn save_current_branch(&self, branch_name: Option<&str>) -> Result<(), StorageError> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        match branch_name {
            Some(name) => {
                self.conn.execute(
                    r#"
                    INSERT OR REPLACE INTO refs (name, value, updated_at)
                    VALUES ('CURRENT_BRANCH', ?1, ?2)
                    "#,
                    params![name, timestamp],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM refs WHERE name = 'CURRENT_BRANCH'",
                    [],
                )?;
            }
        }
        Ok(())
    }

    /// Load current branch reference
    pub fn load_current_branch(&self) -> Result<Option<String>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT value FROM refs WHERE name = 'CURRENT_BRANCH'"
        )?;

        match stmt.query_row([], |row| row.get(0)) {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(StorageError::SqliteError(e)),
        }
    }

    /// Save entire repository state
    pub fn save_repository(&self, repo: &Repository, head: Option<&CommitId>, current_branch: Option<&str>) -> Result<(), StorageError> {
        // Save all commits
        for commit in repo.commits.values() {
            self.save_commit(commit)?;
        }

        // Save all branches
        for branch in repo.branches.values() {
            self.save_branch(branch)?;
        }

        // Save HEAD
        if let Some(head_id) = head {
            self.save_head(head_id)?;
        }

        // Save current branch
        self.save_current_branch(current_branch)?;

        Ok(())
    }

    /// Load entire repository state
    pub fn load_repository(&self) -> Result<(Repository, Option<CommitId>, Option<String>), StorageError> {
        let mut repo = Repository::new();

        // Load all commits
        let mut stmt = self.conn.prepare(
            "SELECT id FROM commits"
        )?;
        
        let commit_ids: Vec<String> = stmt.query_map([], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;

        for id in commit_ids {
            let commit = self.load_commit(&id)?;
            repo.add_commit(commit);
        }

        // Load all branches
        let branches = self.load_branches()?;
        for branch in branches {
            repo.set_branch(branch);
        }

        // Load HEAD
        let head = self.load_head()?;

        // Load current branch
        let current_branch = self.load_current_branch()?;

        Ok((repo, head, current_branch))
    }

    /// Check database integrity
    pub fn check_integrity(&self) -> Result<bool, StorageError> {
        let result: String = self.conn.query_row(
            "PRAGMA integrity_check",
            [],
            |row| row.get(0),
        )?;
        Ok(result == "ok")
    }

    /// Get commit count
    pub fn commit_count(&self) -> Result<usize, StorageError> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM commits",
            [],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_snapshot() -> SceneSnapshot {
        SceneSnapshot::new()
    }

    fn create_test_commit(message: &str) -> Commit {
        Commit::new(
            vec![],
            1000,
            message.to_string(),
            "TestAuthor".to_string(),
            create_test_snapshot(),
        )
    }

    #[test]
    fn test_compression_roundtrip() {
        let snapshot = create_test_snapshot();
        
        let compressed = CompressedStorage::compress_scene(&snapshot).unwrap();
        let decompressed = CompressedStorage::decompress_scene(&compressed).unwrap();
        
        assert_eq!(snapshot.entities.len(), decompressed.entities.len());
    }

    #[test]
    fn test_save_load_commit() {
        let engine = StorageEngine::in_memory().unwrap();
        let commit = create_test_commit("Test commit");
        
        engine.save_commit(&commit).unwrap();
        let loaded = engine.load_commit(&commit.id).unwrap();
        
        assert_eq!(commit.id, loaded.id);
        assert_eq!(commit.message, loaded.message);
        assert_eq!(commit.author, loaded.author);
    }

    #[test]
    fn test_save_load_branch() {
        let engine = StorageEngine::in_memory().unwrap();
        let commit = create_test_commit("Test");
        engine.save_commit(&commit).unwrap();
        
        let branch = Branch::new("main".to_string(), commit.id.clone(), 1000);
        engine.save_branch(&branch).unwrap();
        
        let branches = engine.load_branches().unwrap();
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].name, "main");
    }

    #[test]
    fn test_save_load_head() {
        let engine = StorageEngine::in_memory().unwrap();
        let commit = create_test_commit("Test");
        engine.save_commit(&commit).unwrap();
        
        engine.save_head(&commit.id).unwrap();
        let head = engine.load_head().unwrap();
        
        assert_eq!(head, Some(commit.id));
    }

    #[test]
    fn test_repository_roundtrip() {
        let engine = StorageEngine::in_memory().unwrap();
        
        let mut repo = Repository::new();
        let commit1 = create_test_commit("First");
        let commit2 = create_test_commit("Second");
        
        repo.add_commit(commit1.clone());
        repo.add_commit(commit2.clone());
        
        let branch = Branch::new("main".to_string(), commit2.id.clone(), 1000);
        repo.set_branch(branch);
        
        engine.save_repository(&repo, Some(&commit2.id), Some("main")).unwrap();
        
        let (loaded_repo, head, current_branch) = engine.load_repository().unwrap();
        
        assert_eq!(loaded_repo.commit_count(), 2);
        assert_eq!(head, Some(commit2.id));
        assert_eq!(current_branch, Some("main".to_string()));
    }

    #[test]
    fn test_integrity_check() {
        let engine = StorageEngine::in_memory().unwrap();
        assert!(engine.check_integrity().unwrap());
    }
}

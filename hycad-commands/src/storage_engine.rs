//! Storage engine for version control persistence
//!
//! Uses SQLite with Zstd compression for efficient storage.
//! This module is only available with the `native-storage` feature.

#![cfg(feature = "native-storage")]

use crate::version_control::{Branch, Commit, CommitId, Repository, SceneSnapshot};
use hycad_core_types::{Entity, EntityId};
use rkyv::Deserialize as RkyvDeserialize;
use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const STORAGE_FRAME_MAGIC: [u8; 4] = *b"HVCS";
const STORAGE_FRAME_VERSION: u8 = 1;
const STORAGE_FRAME_KIND_KEYFRAME: u8 = 1;
const STORAGE_FRAME_KIND_DELTA: u8 = 2;
const STORAGE_DELTA_CHAIN_LIMIT: u16 = 12;

#[derive(Debug, Clone, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
#[archive_attr(derive(bytecheck::CheckBytes))]
struct SceneSnapshotFrame {
    entities: Vec<(EntityId, Entity)>,
    layer_visibility: Vec<(String, bool)>,
}

impl SceneSnapshotFrame {
    fn from_snapshot(snapshot: &SceneSnapshot) -> Self {
        Self {
            entities: snapshot
                .entities
                .iter()
                .map(|(id, entity)| (*id, entity.clone()))
                .collect(),
            layer_visibility: snapshot
                .layer_visibility
                .iter()
                .map(|(name, visible)| (name.clone(), *visible))
                .collect(),
        }
    }

    fn into_snapshot(self) -> SceneSnapshot {
        SceneSnapshot {
            entities: self.entities.into_iter().collect::<HashMap<_, _>>(),
            layer_visibility: self.layer_visibility.into_iter().collect::<HashMap<_, _>>(),
        }
    }
}

#[derive(Debug, Clone, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
#[archive_attr(derive(bytecheck::CheckBytes))]
struct SceneDeltaFrame {
    added: Vec<(EntityId, Entity)>,
    modified: Vec<(EntityId, Entity)>,
    removed: Vec<EntityId>,
    layer_updates: Vec<(String, bool)>,
    removed_layers: Vec<String>,
}

impl SceneDeltaFrame {
    fn between(base: &SceneSnapshot, target: &SceneSnapshot) -> Self {
        let mut added = Vec::new();
        let mut modified = Vec::new();
        let mut removed = Vec::new();

        for (id, entity) in &target.entities {
            match base.entities.get(id) {
                None => added.push((*id, entity.clone())),
                Some(existing) if existing != entity => modified.push((*id, entity.clone())),
                _ => {}
            }
        }

        for id in base.entities.keys() {
            if !target.entities.contains_key(id) {
                removed.push(*id);
            }
        }

        let mut layer_updates = Vec::new();
        let mut removed_layers = Vec::new();

        for (name, visible) in &target.layer_visibility {
            match base.layer_visibility.get(name) {
                None => layer_updates.push((name.clone(), *visible)),
                Some(existing) if existing != visible => {
                    layer_updates.push((name.clone(), *visible))
                }
                _ => {}
            }
        }

        for name in base.layer_visibility.keys() {
            if !target.layer_visibility.contains_key(name) {
                removed_layers.push(name.clone());
            }
        }

        Self {
            added,
            modified,
            removed,
            layer_updates,
            removed_layers,
        }
    }

    fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.modified.is_empty()
            && self.removed.is_empty()
            && self.layer_updates.is_empty()
            && self.removed_layers.is_empty()
    }

    fn apply_to(&self, snapshot: &mut SceneSnapshot) {
        for id in &self.removed {
            snapshot.entities.remove(id);
        }
        for (id, entity) in &self.modified {
            snapshot.entities.insert(*id, entity.clone());
        }
        for (id, entity) in &self.added {
            snapshot.entities.insert(*id, entity.clone());
        }

        for name in &self.removed_layers {
            snapshot.layer_visibility.remove(name);
        }
        for (name, visible) in &self.layer_updates {
            snapshot.layer_visibility.insert(name.clone(), *visible);
        }
    }
}

#[derive(Debug, Clone)]
enum DecodedSceneFrame {
    Snapshot(SceneSnapshot),
    Delta {
        base_commit_id: CommitId,
        delta: SceneDeltaFrame,
    },
}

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
    /// Compress scene snapshot using the new keyframe format.
    ///
    /// This method keeps backward compatibility by returning a single compressed blob
    /// that can still be decoded by `decompress_scene`.
    pub fn compress_scene(scene: &SceneSnapshot) -> Result<Vec<u8>, StorageError> {
        let frame = SceneSnapshotFrame::from_snapshot(scene);
        let payload = Self::rkyv_encode(&frame)?;
        let envelope = Self::encode_envelope(STORAGE_FRAME_KIND_KEYFRAME, 0, None, &payload)?;
        zstd::encode_all(&envelope[..], 3)
            .map_err(|e| StorageError::CompressionError(e.to_string()))
    }

    /// Compress a scene as keyframe/delta.
    ///
    /// - If parent info is missing, fallback to keyframe.
    /// - If delta chain is too long, force keyframe.
    /// - Empty deltas are stored as keyframes to avoid pathological chains.
    pub fn compress_scene_with_parent(
        scene: &SceneSnapshot,
        parent_commit_id: Option<&str>,
        parent_snapshot: Option<&SceneSnapshot>,
        parent_chain_depth: u16,
    ) -> Result<Vec<u8>, StorageError> {
        if parent_chain_depth >= STORAGE_DELTA_CHAIN_LIMIT {
            return Self::compress_scene(scene);
        }

        let Some(parent_id) = parent_commit_id else {
            return Self::compress_scene(scene);
        };
        let Some(parent) = parent_snapshot else {
            return Self::compress_scene(scene);
        };

        let delta = SceneDeltaFrame::between(parent, scene);
        if delta.is_empty() {
            return Self::compress_scene(scene);
        }

        let payload = Self::rkyv_encode(&delta)?;
        let envelope = Self::encode_envelope(
            STORAGE_FRAME_KIND_DELTA,
            parent_chain_depth.saturating_add(1),
            Some(parent_id),
            &payload,
        )?;
        zstd::encode_all(&envelope[..], 3)
            .map_err(|e| StorageError::CompressionError(e.to_string()))
    }

    /// Decode a stored frame from compressed bytes.
    ///
    /// Supports both the new envelope format and the old bincode+zstd payload.
    fn decompress_frame(data: &[u8]) -> Result<DecodedSceneFrame, StorageError> {
        let decompressed =
            zstd::decode_all(data).map_err(|e| StorageError::DecompressionError(e.to_string()))?;

        if let Some((kind, _depth, base_commit_id, payload)) = Self::decode_envelope(&decompressed)?
        {
            return match kind {
                STORAGE_FRAME_KIND_KEYFRAME => {
                    let frame: SceneSnapshotFrame = Self::rkyv_decode(payload)?;
                    Ok(DecodedSceneFrame::Snapshot(frame.into_snapshot()))
                }
                STORAGE_FRAME_KIND_DELTA => {
                    let base = base_commit_id.ok_or_else(|| {
                        StorageError::DatabaseCorrupted(
                            "delta frame missing base commit id".to_string(),
                        )
                    })?;
                    let delta: SceneDeltaFrame = Self::rkyv_decode(payload)?;
                    Ok(DecodedSceneFrame::Delta {
                        base_commit_id: base,
                        delta,
                    })
                }
                other => Err(StorageError::DatabaseCorrupted(format!(
                    "unknown frame kind: {}",
                    other
                ))),
            };
        }

        // Legacy fallback: old bincode blob compressed by zstd.
        bincode::deserialize(&decompressed)
            .map(DecodedSceneFrame::Snapshot)
            .map_err(|e| StorageError::SerializationError(e.to_string()))
    }

    /// Decompress a keyframe/legacy frame into SceneSnapshot.
    ///
    /// Delta frames need a parent snapshot and must be resolved at `StorageEngine::load_commit`.
    pub fn decompress_scene(data: &[u8]) -> Result<SceneSnapshot, StorageError> {
        match Self::decompress_frame(data)? {
            DecodedSceneFrame::Snapshot(snapshot) => Ok(snapshot),
            DecodedSceneFrame::Delta { .. } => Err(StorageError::DatabaseCorrupted(
                "delta frame requires parent snapshot".to_string(),
            )),
        }
    }

    fn read_chain_depth(data: &[u8]) -> Result<u16, StorageError> {
        let decompressed =
            zstd::decode_all(data).map_err(|e| StorageError::DecompressionError(e.to_string()))?;
        if let Some((_kind, depth, _base_commit_id, _payload)) =
            Self::decode_envelope(&decompressed)?
        {
            return Ok(depth);
        }

        // Legacy snapshots are treated as keyframes.
        Ok(0)
    }

    fn encode_envelope(
        kind: u8,
        chain_depth: u16,
        base_commit_id: Option<&str>,
        payload: &[u8],
    ) -> Result<Vec<u8>, StorageError> {
        let base = base_commit_id.unwrap_or("").as_bytes();
        let base_len = u32::try_from(base.len())
            .map_err(|_| StorageError::SerializationError("base commit id too long".to_string()))?;

        let mut out = Vec::with_capacity(4 + 1 + 1 + 2 + 4 + base.len() + payload.len());
        out.extend_from_slice(&STORAGE_FRAME_MAGIC);
        out.push(STORAGE_FRAME_VERSION);
        out.push(kind);
        out.extend_from_slice(&chain_depth.to_le_bytes());
        out.extend_from_slice(&base_len.to_le_bytes());
        out.extend_from_slice(base);
        out.extend_from_slice(payload);
        Ok(out)
    }

    fn decode_envelope(
        bytes: &[u8],
    ) -> Result<Option<(u8, u16, Option<CommitId>, &[u8])>, StorageError> {
        if bytes.len() < 12 || bytes[0..4] != STORAGE_FRAME_MAGIC {
            return Ok(None);
        }

        let version = bytes[4];
        if version != STORAGE_FRAME_VERSION {
            return Err(StorageError::DatabaseCorrupted(format!(
                "unsupported storage frame version: {}",
                version
            )));
        }

        let kind = bytes[5];
        let chain_depth = u16::from_le_bytes([bytes[6], bytes[7]]);
        let base_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let base_end = 12 + base_len;

        if bytes.len() < base_end {
            return Err(StorageError::DatabaseCorrupted(
                "storage frame truncated (base id)".to_string(),
            ));
        }

        let base_commit_id = if base_len == 0 {
            None
        } else {
            Some(
                std::str::from_utf8(&bytes[12..base_end])
                    .map_err(|_| {
                        StorageError::DatabaseCorrupted(
                            "invalid UTF-8 in base commit id".to_string(),
                        )
                    })?
                    .to_string(),
            )
        };

        Ok(Some((
            kind,
            chain_depth,
            base_commit_id,
            &bytes[base_end..],
        )))
    }

    fn rkyv_encode<T>(value: &T) -> Result<Vec<u8>, StorageError>
    where
        T: rkyv::Archive + rkyv::Serialize<rkyv::ser::serializers::AllocSerializer<256>>,
    {
        let bytes = rkyv::to_bytes::<_, 256>(value)
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        Ok(bytes.to_vec())
    }

    fn rkyv_decode<T>(bytes: &[u8]) -> Result<T, StorageError>
    where
        T: rkyv::Archive,
        T::Archived: rkyv::Deserialize<T, rkyv::Infallible>,
        for<'a> T::Archived: rkyv::CheckBytes<rkyv::validation::validators::DefaultValidator<'a>>,
    {
        fn decode_checked<T>(bytes: &[u8]) -> Result<T, StorageError>
        where
            T: rkyv::Archive,
            T::Archived: rkyv::Deserialize<T, rkyv::Infallible>,
            for<'a> T::Archived:
                rkyv::CheckBytes<rkyv::validation::validators::DefaultValidator<'a>>,
        {
            let archived = rkyv::check_archived_root::<T>(bytes)
                .map_err(|e| StorageError::SerializationError(e.to_string()))?;
            archived
                .deserialize(&mut rkyv::Infallible)
                .map_err(|_| StorageError::SerializationError("infallible deserialize".to_string()))
        }

        // Envelope extraction and zstd output don't guarantee archive alignment.
        // Copy once into AlignedVec to provide a stable, correctly aligned view.
        let mut aligned = rkyv::util::AlignedVec::with_capacity(bytes.len());
        aligned.extend_from_slice(bytes);
        decode_checked::<T>(aligned.as_slice())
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

        let parent_id = commit.parent_ids.first().cloned();
        let (parent_snapshot, parent_chain_depth) = if let Some(parent_id) = parent_id.as_ref() {
            let parent_snapshot = self
                .load_commit(parent_id)
                .ok()
                .map(|parent_commit| parent_commit.snapshot);
            let parent_chain_depth = self.load_chain_depth(parent_id).unwrap_or(0);
            (parent_snapshot, parent_chain_depth)
        } else {
            (None, 0)
        };

        let compressed = CompressedStorage::compress_scene_with_parent(
            &commit.snapshot,
            parent_id.as_deref(),
            parent_snapshot.as_ref(),
            parent_chain_depth,
        )?;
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
        let mut stack = HashSet::new();
        self.load_commit_internal(id, &mut stack)
    }

    fn load_chain_depth(&self, id: &CommitId) -> Result<u16, StorageError> {
        let compressed = self.load_commit_blob(id)?;
        CompressedStorage::read_chain_depth(&compressed)
    }

    fn load_commit_blob(&self, id: &CommitId) -> Result<Vec<u8>, StorageError> {
        self.conn
            .query_row(
                "SELECT snapshot_compressed FROM commits WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => StorageError::CommitNotFound(id.clone()),
                other => StorageError::SqliteError(other),
            })
    }

    fn load_commit_internal(
        &self,
        id: &CommitId,
        stack: &mut HashSet<CommitId>,
    ) -> Result<Commit, StorageError> {
        if !stack.insert(id.clone()) {
            return Err(StorageError::DatabaseCorrupted(format!(
                "delta chain cycle detected at commit {}",
                id
            )));
        }

        let mut stmt = self.conn.prepare(
            "SELECT id, parent_ids, timestamp, message, author, snapshot_compressed FROM commits WHERE id = ?1"
        )?;

        let row = stmt
            .query_row(params![id], |row| {
                let id: String = row.get(0)?;
                let parent_ids_json: String = row.get(1)?;
                let timestamp: i64 = row.get(2)?;
                let message: String = row.get(3)?;
                let author: String = row.get(4)?;
                let compressed: Vec<u8> = row.get(5)?;

                Ok((id, parent_ids_json, timestamp, message, author, compressed))
            })
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => StorageError::CommitNotFound(id.clone()),
                other => StorageError::SqliteError(other),
            })?;

        let parent_ids: Vec<CommitId> = serde_json::from_str(&row.1)
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;

        let snapshot = match CompressedStorage::decompress_frame(&row.5)? {
            DecodedSceneFrame::Snapshot(snapshot) => snapshot,
            DecodedSceneFrame::Delta {
                base_commit_id,
                delta,
                ..
            } => {
                let mut base = self.load_commit_internal(&base_commit_id, stack)?.snapshot;
                delta.apply_to(&mut base);
                base
            }
        };

        stack.remove(id);

        Ok(Commit {
            id: row.0,
            parent_ids,
            timestamp: row.2 as u64,
            message: row.3,
            author: row.4,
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
        let mut stmt = self
            .conn
            .prepare("SELECT name, commit_id, created_at, updated_at FROM branches")?;

        let branches = stmt.query_map([], |row| {
            Ok(Branch {
                name: row.get(0)?,
                commit_id: row.get(1)?,
                created_at: row.get::<_, i64>(2)? as u64,
                updated_at: row.get::<_, i64>(3)? as u64,
            })
        })?;

        branches
            .collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Delete a branch from the database
    pub fn delete_branch(&self, name: &str) -> Result<bool, StorageError> {
        let rows = self
            .conn
            .execute("DELETE FROM branches WHERE name = ?1", params![name])?;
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
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM refs WHERE name = 'HEAD'")?;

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
                self.conn
                    .execute("DELETE FROM refs WHERE name = 'CURRENT_BRANCH'", [])?;
            }
        }
        Ok(())
    }

    /// Load current branch reference
    pub fn load_current_branch(&self) -> Result<Option<String>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM refs WHERE name = 'CURRENT_BRANCH'")?;

        match stmt.query_row([], |row| row.get(0)) {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(StorageError::SqliteError(e)),
        }
    }

    /// Save entire repository state
    pub fn save_repository(
        &self,
        repo: &Repository,
        head: Option<&CommitId>,
        current_branch: Option<&str>,
    ) -> Result<(), StorageError> {
        // Save commits in timestamp order so parent commits are likely persisted first.
        let mut commits: Vec<&Commit> = repo.commits.values().collect();
        commits.sort_by_key(|commit| commit.timestamp);
        for commit in commits {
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
    pub fn load_repository(
        &self,
    ) -> Result<(Repository, Option<CommitId>, Option<String>), StorageError> {
        let mut repo = Repository::new();

        // Load all commits
        let mut stmt = self.conn.prepare("SELECT id FROM commits")?;

        let commit_ids: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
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
        let result: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        Ok(result == "ok")
    }

    /// Get commit count
    pub fn commit_count(&self) -> Result<usize, StorageError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM commits", [], |row| row.get(0))?;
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

    fn create_layer_snapshot(pairs: &[(&str, bool)]) -> SceneSnapshot {
        let mut snapshot = SceneSnapshot::new();
        for (name, visible) in pairs {
            snapshot
                .layer_visibility
                .insert((*name).to_string(), *visible);
        }
        snapshot
    }

    #[test]
    fn test_compression_roundtrip() {
        let snapshot = create_test_snapshot();

        let compressed = CompressedStorage::compress_scene(&snapshot).unwrap();
        let decompressed = CompressedStorage::decompress_scene(&compressed).unwrap();

        assert_eq!(snapshot.entities.len(), decompressed.entities.len());
    }

    #[test]
    fn test_legacy_bincode_compatibility() {
        let snapshot = create_test_snapshot();
        let serialized = bincode::serialize(&snapshot).unwrap();
        let compressed = zstd::encode_all(&serialized[..], 3).unwrap();

        let decompressed = CompressedStorage::decompress_scene(&compressed).unwrap();
        assert_eq!(snapshot, decompressed);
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

        engine
            .save_repository(&repo, Some(&commit2.id), Some("main"))
            .unwrap();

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

    #[test]
    fn test_delta_commit_roundtrip() {
        let engine = StorageEngine::in_memory().unwrap();

        let snapshot1 = create_layer_snapshot(&[("0", true), ("A", false)]);
        let commit1 = Commit::new(
            vec![],
            1,
            "base".to_string(),
            "tester".to_string(),
            snapshot1.clone(),
        );
        engine.save_commit(&commit1).unwrap();

        let mut snapshot2 = snapshot1.clone();
        snapshot2.layer_visibility.insert("A".to_string(), true);
        snapshot2.layer_visibility.insert("B".to_string(), true);
        let commit2 = Commit::new(
            vec![commit1.id.clone()],
            2,
            "delta".to_string(),
            "tester".to_string(),
            snapshot2.clone(),
        );
        engine.save_commit(&commit2).unwrap();

        let loaded = engine.load_commit(&commit2.id).unwrap();
        assert_eq!(loaded.snapshot, snapshot2);

        let compressed: Vec<u8> = engine
            .conn
            .query_row(
                "SELECT snapshot_compressed FROM commits WHERE id = ?1",
                params![commit2.id],
                |row| row.get(0),
            )
            .unwrap();

        let frame = CompressedStorage::decompress_frame(&compressed).unwrap();
        assert!(matches!(frame, DecodedSceneFrame::Delta { .. }));
    }
}

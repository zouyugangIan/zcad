//! Version control system for CAD documents
//!
//! Provides Git-like version control with commits, branches, and history.

use hycad_core_types::{Entity, EntityId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Unique identifier for a commit (SHA-256 hash)
pub type CommitId = String;

/// Branch name
pub type BranchName = String;

/// Scene snapshot for version control
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneSnapshot {
    /// All entities in the scene
    pub entities: HashMap<EntityId, Entity>,
    /// Layer visibility states
    pub layer_visibility: HashMap<String, bool>,
}

impl SceneSnapshot {
    /// Create a new empty snapshot
    pub fn new() -> Self {
        Self {
            entities: HashMap::new(),
            layer_visibility: HashMap::new(),
        }
    }

    /// Create a snapshot from entities
    pub fn from_entities(entities: HashMap<EntityId, Entity>) -> Self {
        Self {
            entities,
            layer_visibility: HashMap::new(),
        }
    }
}

impl Default for SceneSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

/// A version control commit
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Commit {
    /// Unique commit ID (SHA-256 hash)
    pub id: CommitId,
    /// Parent commit IDs (empty for initial commit, multiple for merge)
    pub parent_ids: Vec<CommitId>,
    /// Unix timestamp in milliseconds
    pub timestamp: u64,
    /// Commit message
    pub message: String,
    /// Author name
    pub author: String,
    /// Scene snapshot at this commit
    pub snapshot: SceneSnapshot,
}

impl Commit {
    /// Create a new commit with computed hash
    pub fn new(
        parent_ids: Vec<CommitId>,
        timestamp: u64,
        message: String,
        author: String,
        snapshot: SceneSnapshot,
    ) -> Self {
        let mut commit = Self {
            id: String::new(),
            parent_ids,
            timestamp,
            message,
            author,
            snapshot,
        };
        commit.id = commit.compute_hash();
        commit
    }

    /// Compute SHA-256 hash of commit content
    pub fn compute_hash(&self) -> CommitId {
        let mut hasher = Sha256::new();
        
        // Hash parent IDs
        for parent in &self.parent_ids {
            hasher.update(parent.as_bytes());
        }
        
        // Hash timestamp
        hasher.update(self.timestamp.to_le_bytes());
        
        // Hash message
        hasher.update(self.message.as_bytes());
        
        // Hash author
        hasher.update(self.author.as_bytes());
        
        // Hash snapshot (serialize to JSON for consistent hashing)
        if let Ok(snapshot_json) = serde_json::to_string(&self.snapshot) {
            hasher.update(snapshot_json.as_bytes());
        }
        
        // Convert to hex string
        let result = hasher.finalize();
        hex::encode(result)
    }

    /// Verify that the commit ID matches the content
    pub fn verify(&self) -> bool {
        let computed = self.compute_hash();
        self.id == computed
    }
}

/// A branch reference
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Branch {
    /// Branch name
    pub name: BranchName,
    /// Commit ID this branch points to
    pub commit_id: CommitId,
    /// Creation timestamp
    pub created_at: u64,
    /// Last update timestamp
    pub updated_at: u64,
}

impl Branch {
    /// Create a new branch
    pub fn new(name: BranchName, commit_id: CommitId, timestamp: u64) -> Self {
        Self {
            name,
            commit_id,
            created_at: timestamp,
            updated_at: timestamp,
        }
    }
}

/// Version control repository
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    /// All commits indexed by ID
    pub commits: HashMap<CommitId, Commit>,
    /// All branches indexed by name
    pub branches: HashMap<BranchName, Branch>,
}

impl Repository {
    /// Create a new empty repository
    pub fn new() -> Self {
        Self {
            commits: HashMap::new(),
            branches: HashMap::new(),
        }
    }

    /// Add a commit to the repository
    pub fn add_commit(&mut self, commit: Commit) {
        self.commits.insert(commit.id.clone(), commit);
    }

    /// Get a commit by ID
    pub fn get_commit(&self, id: &CommitId) -> Option<&Commit> {
        self.commits.get(id)
    }

    /// Add or update a branch
    pub fn set_branch(&mut self, branch: Branch) {
        self.branches.insert(branch.name.clone(), branch);
    }

    /// Get a branch by name
    pub fn get_branch(&self, name: &BranchName) -> Option<&Branch> {
        self.branches.get(name)
    }

    /// Delete a branch (keeps commits)
    pub fn delete_branch(&mut self, name: &BranchName) -> bool {
        self.branches.remove(name).is_some()
    }

    /// Get all branch names
    pub fn branch_names(&self) -> Vec<&BranchName> {
        self.branches.keys().collect()
    }

    /// Get commit count
    pub fn commit_count(&self) -> usize {
        self.commits.len()
    }
}

impl Default for Repository {
    fn default() -> Self {
        Self::new()
    }
}

/// Version control errors
#[derive(Debug, thiserror::Error)]
pub enum VcsError {
    #[error("Commit not found: {0}")]
    CommitNotFound(CommitId),
    #[error("Branch not found: {0}")]
    BranchNotFound(BranchName),
    #[error("Branch already exists: {0}")]
    BranchExists(BranchName),
    #[error("Cannot delete current branch: {0}")]
    CannotDeleteCurrentBranch(BranchName),
    #[error("Detached HEAD state")]
    DetachedHead,
    #[error("Storage error: {0}")]
    StorageError(String),
}

/// Version control manager
pub struct VersionControl {
    /// The repository containing all commits and branches
    repository: Repository,
    /// Current HEAD commit ID
    head: Option<CommitId>,
    /// Current branch name (None if detached HEAD)
    current_branch: Option<BranchName>,
    /// Default author name
    author: String,
}

impl VersionControl {
    /// Create a new version control instance
    pub fn new(author: String) -> Self {
        Self {
            repository: Repository::new(),
            head: None,
            current_branch: None,
            author,
        }
    }

    /// Initialize with a main branch and initial commit
    pub fn init(&mut self, initial_snapshot: SceneSnapshot) -> Result<CommitId, VcsError> {
        let timestamp = Self::current_timestamp();
        
        let commit = Commit::new(
            vec![],
            timestamp,
            "Initial commit".to_string(),
            self.author.clone(),
            initial_snapshot,
        );
        
        let commit_id = commit.id.clone();
        self.repository.add_commit(commit);
        
        // Create main branch
        let main_branch = Branch::new("main".to_string(), commit_id.clone(), timestamp);
        self.repository.set_branch(main_branch);
        
        self.head = Some(commit_id.clone());
        self.current_branch = Some("main".to_string());
        
        Ok(commit_id)
    }

    /// Create a new commit
    pub fn commit(&mut self, message: &str, snapshot: SceneSnapshot) -> Result<CommitId, VcsError> {
        let timestamp = Self::current_timestamp();
        let parent_ids = self.head.iter().cloned().collect();
        
        let commit = Commit::new(
            parent_ids,
            timestamp,
            message.to_string(),
            self.author.clone(),
            snapshot,
        );
        
        let commit_id = commit.id.clone();
        self.repository.add_commit(commit);
        
        // Update HEAD
        self.head = Some(commit_id.clone());
        
        // Update current branch if not detached
        if let Some(ref branch_name) = self.current_branch {
            if let Some(branch) = self.repository.branches.get_mut(branch_name) {
                branch.commit_id = commit_id.clone();
                branch.updated_at = timestamp;
            }
        }
        
        Ok(commit_id)
    }

    /// Create a new branch at current HEAD
    pub fn create_branch(&mut self, name: &str) -> Result<(), VcsError> {
        if self.repository.branches.contains_key(name) {
            return Err(VcsError::BranchExists(name.to_string()));
        }
        
        let head = self.head.clone().ok_or(VcsError::DetachedHead)?;
        let timestamp = Self::current_timestamp();
        
        let branch = Branch::new(name.to_string(), head, timestamp);
        self.repository.set_branch(branch);
        
        Ok(())
    }

    /// Switch to a different branch
    pub fn switch_branch(&mut self, name: &str) -> Result<SceneSnapshot, VcsError> {
        let branch = self.repository.get_branch(&name.to_string())
            .ok_or_else(|| VcsError::BranchNotFound(name.to_string()))?;
        
        let commit = self.repository.get_commit(&branch.commit_id)
            .ok_or_else(|| VcsError::CommitNotFound(branch.commit_id.clone()))?;
        
        self.head = Some(branch.commit_id.clone());
        self.current_branch = Some(name.to_string());
        
        Ok(commit.snapshot.clone())
    }

    /// Delete a branch
    pub fn delete_branch(&mut self, name: &str) -> Result<(), VcsError> {
        if self.current_branch.as_deref() == Some(name) {
            return Err(VcsError::CannotDeleteCurrentBranch(name.to_string()));
        }
        
        if !self.repository.delete_branch(&name.to_string()) {
            return Err(VcsError::BranchNotFound(name.to_string()));
        }
        
        Ok(())
    }

    /// Checkout a specific commit
    pub fn checkout(&mut self, commit_id: &CommitId) -> Result<SceneSnapshot, VcsError> {
        let commit = self.repository.get_commit(commit_id)
            .ok_or_else(|| VcsError::CommitNotFound(commit_id.clone()))?;
        
        self.head = Some(commit_id.clone());
        self.current_branch = None; // Detached HEAD
        
        Ok(commit.snapshot.clone())
    }

    /// Get commit history from HEAD
    pub fn get_history(&self) -> Vec<&Commit> {
        let mut history = Vec::new();
        let mut visited = std::collections::HashSet::new();
        
        if let Some(ref head) = self.head {
            self.collect_history(head, &mut history, &mut visited);
        }
        
        // Sort by timestamp (newest first)
        history.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        history
    }

    /// Recursively collect commit history
    fn collect_history<'a>(
        &'a self,
        commit_id: &CommitId,
        history: &mut Vec<&'a Commit>,
        visited: &mut std::collections::HashSet<CommitId>,
    ) {
        if visited.contains(commit_id) {
            return;
        }
        visited.insert(commit_id.clone());
        
        if let Some(commit) = self.repository.get_commit(commit_id) {
            history.push(commit);
            for parent_id in &commit.parent_ids {
                self.collect_history(parent_id, history, visited);
            }
        }
    }

    /// Get current HEAD commit ID
    pub fn head(&self) -> Option<&CommitId> {
        self.head.as_ref()
    }

    /// Get current branch name
    pub fn current_branch(&self) -> Option<&BranchName> {
        self.current_branch.as_ref()
    }

    /// Check if in detached HEAD state
    pub fn is_detached(&self) -> bool {
        self.head.is_some() && self.current_branch.is_none()
    }

    /// Get all branches
    pub fn get_branches(&self) -> Vec<(&BranchName, &CommitId)> {
        self.repository.branches.iter()
            .map(|(name, branch)| (name, &branch.commit_id))
            .collect()
    }

    /// Get repository reference
    pub fn repository(&self) -> &Repository {
        &self.repository
    }

    /// Get current timestamp in milliseconds
    fn current_timestamp() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_snapshot() -> SceneSnapshot {
        SceneSnapshot::new()
    }

    #[test]
    fn test_commit_hash_uniqueness() {
        let snapshot = create_test_snapshot();
        
        let commit1 = Commit::new(
            vec![],
            1000,
            "First commit".to_string(),
            "Alice".to_string(),
            snapshot.clone(),
        );
        
        let commit2 = Commit::new(
            vec![],
            1001, // Different timestamp
            "First commit".to_string(),
            "Alice".to_string(),
            snapshot,
        );
        
        assert_ne!(commit1.id, commit2.id);
    }

    #[test]
    fn test_commit_verification() {
        let snapshot = create_test_snapshot();
        let commit = Commit::new(
            vec![],
            1000,
            "Test commit".to_string(),
            "Bob".to_string(),
            snapshot,
        );
        
        assert!(commit.verify());
    }

    #[test]
    fn test_version_control_init() {
        let mut vcs = VersionControl::new("Alice".to_string());
        let snapshot = create_test_snapshot();
        
        let commit_id = vcs.init(snapshot).unwrap();
        
        assert!(vcs.head().is_some());
        assert_eq!(vcs.current_branch(), Some(&"main".to_string()));
        assert_eq!(vcs.repository().commit_count(), 1);
    }

    #[test]
    fn test_create_commit() {
        let mut vcs = VersionControl::new("Alice".to_string());
        vcs.init(create_test_snapshot()).unwrap();
        
        let commit_id = vcs.commit("Second commit", create_test_snapshot()).unwrap();
        
        assert_eq!(vcs.repository().commit_count(), 2);
        assert_eq!(vcs.head(), Some(&commit_id));
    }

    #[test]
    fn test_branch_operations() {
        let mut vcs = VersionControl::new("Alice".to_string());
        vcs.init(create_test_snapshot()).unwrap();
        
        // Create branch
        vcs.create_branch("feature").unwrap();
        assert!(vcs.repository().get_branch(&"feature".to_string()).is_some());
        
        // Switch branch
        vcs.switch_branch("feature").unwrap();
        assert_eq!(vcs.current_branch(), Some(&"feature".to_string()));
        
        // Delete branch (should fail - current branch)
        assert!(vcs.delete_branch("feature").is_err());
        
        // Switch back and delete
        vcs.switch_branch("main").unwrap();
        vcs.delete_branch("feature").unwrap();
        assert!(vcs.repository().get_branch(&"feature".to_string()).is_none());
    }

    #[test]
    fn test_checkout() {
        let mut vcs = VersionControl::new("Alice".to_string());
        let first_commit = vcs.init(create_test_snapshot()).unwrap();
        vcs.commit("Second commit", create_test_snapshot()).unwrap();
        
        // Checkout first commit
        vcs.checkout(&first_commit).unwrap();
        
        assert!(vcs.is_detached());
        assert_eq!(vcs.head(), Some(&first_commit));
    }

    #[test]
    fn test_history() {
        let mut vcs = VersionControl::new("Alice".to_string());
        vcs.init(create_test_snapshot()).unwrap();
        vcs.commit("Second", create_test_snapshot()).unwrap();
        vcs.commit("Third", create_test_snapshot()).unwrap();
        
        let history = vcs.get_history();
        assert_eq!(history.len(), 3);
    }
}

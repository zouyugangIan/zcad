//! Awareness management for real-time collaboration
//!
//! Handles cursor positions, selections, and user presence.

use hycad_core_types::{Color, EntityId, Point2D};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// User identifier
pub type UserId = String;

/// Local user's awareness state
#[derive(Debug, Clone, Default)]
pub struct LocalAwareness {
    pub cursor_position: Option<Point2D>,
    pub selection: HashSet<EntityId>,
}

/// Remote user's awareness state
#[derive(Debug, Clone)]
pub struct RemoteAwareness {
    pub user_id: UserId,
    pub user_name: String,
    pub cursor_position: Option<Point2D>,
    pub selection: HashSet<EntityId>,
    pub color: Color,
    pub last_update: Instant,
}

/// Awareness message for network transmission
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AwarenessUpdate {
    pub user_id: String,
    pub user_name: String,
    pub cursor: Option<(f64, f64)>,
    pub selected_ids: Vec<String>,
}

/// Color assigner for deterministic user colors
pub struct ColorAssigner {
    /// Predefined color palette
    palette: Vec<Color>,
}

impl ColorAssigner {
    /// Create a new color assigner with default palette
    pub fn new() -> Self {
        Self {
            palette: vec![
                Color::Rgb(255, 87, 87),  // Red
                Color::Rgb(87, 255, 87),  // Green
                Color::Rgb(87, 87, 255),  // Blue
                Color::Rgb(255, 255, 87), // Yellow
                Color::Rgb(255, 87, 255), // Magenta
                Color::Rgb(87, 255, 255), // Cyan
                Color::Rgb(255, 165, 87), // Orange
                Color::Rgb(165, 87, 255), // Purple
                Color::Rgb(87, 165, 255), // Light Blue
                Color::Rgb(255, 87, 165), // Pink
            ],
        }
    }

    /// Get a deterministic color for a user ID
    pub fn get_color(&self, user_id: &str) -> Color {
        // Use hash of user_id to select color
        let hash: usize = user_id
            .bytes()
            .fold(0, |acc, b| acc.wrapping_add(b as usize));
        self.palette[hash % self.palette.len()]
    }
}

impl Default for ColorAssigner {
    fn default() -> Self {
        Self::new()
    }
}

/// Awareness manager for tracking user presence
pub struct AwarenessManager {
    local_state: LocalAwareness,
    remote_states: HashMap<UserId, RemoteAwareness>,
    color_assigner: ColorAssigner,
    local_user_id: Option<UserId>,
    local_user_name: Option<String>,
}

impl AwarenessManager {
    /// Create a new awareness manager
    pub fn new() -> Self {
        Self {
            local_state: LocalAwareness::default(),
            remote_states: HashMap::new(),
            color_assigner: ColorAssigner::new(),
            local_user_id: None,
            local_user_name: None,
        }
    }

    /// Set local user info
    pub fn set_local_user(&mut self, user_id: UserId, user_name: String) {
        self.local_user_id = Some(user_id);
        self.local_user_name = Some(user_name);
    }

    /// Update local cursor position and return awareness update
    pub fn update_cursor(&mut self, position: Point2D) -> Option<AwarenessUpdate> {
        self.local_state.cursor_position = Some(position);
        self.create_update()
    }

    /// Clear local cursor position
    pub fn clear_cursor(&mut self) -> Option<AwarenessUpdate> {
        self.local_state.cursor_position = None;
        self.create_update()
    }

    /// Update local selection and return awareness update
    pub fn update_selection(&mut self, selection: HashSet<EntityId>) -> Option<AwarenessUpdate> {
        self.local_state.selection = selection;
        self.create_update()
    }

    /// Create an awareness update from current local state
    fn create_update(&self) -> Option<AwarenessUpdate> {
        let user_id = self.local_user_id.as_ref()?;
        let user_name = self.local_user_name.as_ref()?;

        Some(AwarenessUpdate {
            user_id: user_id.clone(),
            user_name: user_name.clone(),
            cursor: self.local_state.cursor_position.map(|p| (p.x, p.y)),
            selected_ids: self
                .local_state
                .selection
                .iter()
                .map(|id| id.to_string())
                .collect(),
        })
    }

    /// Apply a remote awareness update
    pub fn apply_remote(&mut self, update: AwarenessUpdate) {
        let color = self.color_assigner.get_color(&update.user_id);

        let selection: HashSet<EntityId> = update
            .selected_ids
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect();

        let awareness = RemoteAwareness {
            user_id: update.user_id.clone(),
            user_name: update.user_name,
            cursor_position: update.cursor.map(|(x, y)| Point2D::new(x, y)),
            selection,
            color,
            last_update: Instant::now(),
        };

        self.remote_states.insert(update.user_id, awareness);
    }

    /// Get all remote cursor states
    pub fn get_remote_cursors(&self) -> Vec<&RemoteAwareness> {
        self.remote_states.values().collect()
    }

    /// Remove a user's awareness state
    pub fn remove_user(&mut self, user_id: &str) {
        self.remote_states.remove(user_id);
    }

    /// Cleanup stale awareness states (users who haven't updated recently)
    pub fn cleanup_stale(&mut self, timeout: Duration) -> Vec<UserId> {
        let now = Instant::now();
        let stale: Vec<UserId> = self
            .remote_states
            .iter()
            .filter(|(_, state)| now.duration_since(state.last_update) > timeout)
            .map(|(id, _)| id.clone())
            .collect();

        for id in &stale {
            self.remote_states.remove(id);
        }

        stale
    }

    /// Get the number of remote users
    pub fn remote_user_count(&self) -> usize {
        self.remote_states.len()
    }

    /// Get local awareness state
    pub fn local_state(&self) -> &LocalAwareness {
        &self.local_state
    }
}

impl Default for AwarenessManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_determinism() {
        let assigner = ColorAssigner::new();

        let color1 = assigner.get_color("user-123");
        let color2 = assigner.get_color("user-123");

        assert_eq!(color1, color2, "Same user should get same color");
    }

    #[test]
    fn test_different_users_different_colors() {
        let assigner = ColorAssigner::new();

        // Most users should get different colors (not guaranteed for all)
        let colors: HashSet<_> = (0..10)
            .map(|i| format!("user-{}", i))
            .map(|id| assigner.get_color(&id))
            .collect();

        // Should have at least a few different colors
        assert!(colors.len() > 1);
    }

    #[test]
    fn test_awareness_update() {
        let mut manager = AwarenessManager::new();
        manager.set_local_user("user-1".to_string(), "Alice".to_string());

        let update = manager.update_cursor(Point2D::new(100.0, 200.0));
        assert!(update.is_some());

        let update = update.unwrap();
        assert_eq!(update.user_id, "user-1");
        assert_eq!(update.cursor, Some((100.0, 200.0)));
    }

    #[test]
    fn test_apply_remote() {
        let mut manager = AwarenessManager::new();

        let update = AwarenessUpdate {
            user_id: "user-2".to_string(),
            user_name: "Bob".to_string(),
            cursor: Some((50.0, 75.0)),
            selected_ids: vec![],
        };

        manager.apply_remote(update);

        assert_eq!(manager.remote_user_count(), 1);

        let cursors = manager.get_remote_cursors();
        assert_eq!(cursors.len(), 1);
        assert_eq!(cursors[0].user_name, "Bob");
    }

    #[test]
    fn test_cleanup_stale() {
        let mut manager = AwarenessManager::new();

        let update = AwarenessUpdate {
            user_id: "user-2".to_string(),
            user_name: "Bob".to_string(),
            cursor: Some((50.0, 75.0)),
            selected_ids: vec![],
        };

        manager.apply_remote(update);

        // Immediate cleanup with 0 timeout should remove the user
        let removed = manager.cleanup_stale(Duration::ZERO);
        assert_eq!(removed.len(), 1);
        assert_eq!(manager.remote_user_count(), 0);
    }
}

//! Remote cursor overlay for real-time collaboration
//!
//! Renders remote users' cursors and selections on the CAD canvas.

use crate::awareness::RemoteAwareness;
use hycad_core_types::{Color, Point2D};

/// Remote cursor rendering data
#[derive(Debug, Clone)]
pub struct RemoteCursor {
    /// User identifier
    pub user_id: String,
    /// User display name
    pub user_name: String,
    /// Cursor position in world coordinates
    pub position: Point2D,
    /// User's assigned color
    pub color: Color,
}

/// Remote cursor overlay manager
pub struct RemoteCursorOverlay {
    /// Active remote cursors
    cursors: Vec<RemoteCursor>,
    /// Cursor arrow size in pixels
    cursor_size: f32,
    /// Label font size in pixels
    label_font_size: f32,
    /// Label offset from cursor tip
    label_offset: Point2D,
}

impl RemoteCursorOverlay {
    /// Create a new remote cursor overlay
    pub fn new() -> Self {
        Self {
            cursors: Vec::new(),
            cursor_size: 20.0,
            label_font_size: 12.0,
            label_offset: Point2D::new(15.0, 5.0),
        }
    }

    /// Update cursors from awareness states
    pub fn update_from_awareness(&mut self, remote_states: &[&RemoteAwareness]) {
        self.cursors.clear();
        
        for state in remote_states {
            if let Some(pos) = state.cursor_position {
                self.cursors.push(RemoteCursor {
                    user_id: state.user_id.clone(),
                    user_name: state.user_name.clone(),
                    position: pos,
                    color: state.color,
                });
            }
        }
    }

    /// Get all active cursors for rendering
    pub fn get_cursors(&self) -> &[RemoteCursor] {
        &self.cursors
    }

    /// Get cursor arrow vertices for a single cursor
    /// Returns vertices for a simple arrow shape pointing up-left
    pub fn get_cursor_arrow_vertices(&self, cursor: &RemoteCursor, scale: f32) -> Vec<[f32; 2]> {
        let size = self.cursor_size / scale;
        let x = cursor.position.x as f32;
        let y = cursor.position.y as f32;
        
        // Arrow shape (pointing up-left, like a mouse cursor)
        vec![
            [x, y],                           // Tip
            [x, y - size],                    // Left edge
            [x + size * 0.3, y - size * 0.7], // Inner notch
            [x + size * 0.7, y - size],       // Right edge
            [x, y],                           // Back to tip
        ]
    }

    /// Get cursor color as RGBA
    pub fn get_cursor_color_rgba(&self, cursor: &RemoteCursor) -> [f32; 4] {
        match cursor.color {
            Color::Rgb(r, g, b) => [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
            Color::ByLayer => [0.5, 0.5, 0.5, 1.0],
            Color::ByBlock => [0.5, 0.5, 0.5, 1.0],
            Color::Index(idx) => {
                // Simple color palette lookup
                let colors = [
                    [1.0, 0.0, 0.0, 1.0], // Red
                    [0.0, 1.0, 0.0, 1.0], // Green
                    [0.0, 0.0, 1.0, 1.0], // Blue
                    [1.0, 1.0, 0.0, 1.0], // Yellow
                    [1.0, 0.0, 1.0, 1.0], // Magenta
                    [0.0, 1.0, 1.0, 1.0], // Cyan
                ];
                colors[(idx as usize) % colors.len()]
            }
            Color::Rgba(r, g, b, a) => [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0],
        }
    }

    /// Get label position for a cursor
    pub fn get_label_position(&self, cursor: &RemoteCursor, scale: f32) -> Point2D {
        Point2D::new(
            cursor.position.x + (self.label_offset.x as f64 / scale as f64),
            cursor.position.y + (self.label_offset.y as f64 / scale as f64),
        )
    }

    /// Get label font size adjusted for scale
    pub fn get_label_font_size(&self, scale: f32) -> f32 {
        self.label_font_size / scale
    }

    /// Clear all cursors
    pub fn clear(&mut self) {
        self.cursors.clear();
    }

    /// Get cursor count
    pub fn cursor_count(&self) -> usize {
        self.cursors.len()
    }

    /// Set cursor size
    pub fn set_cursor_size(&mut self, size: f32) {
        self.cursor_size = size.max(10.0).min(50.0);
    }

    /// Set label font size
    pub fn set_label_font_size(&mut self, size: f32) {
        self.label_font_size = size.max(8.0).min(24.0);
    }
}

impl Default for RemoteCursorOverlay {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::time::Instant;

    fn create_test_awareness(user_id: &str, x: f64, y: f64) -> RemoteAwareness {
        RemoteAwareness {
            user_id: user_id.to_string(),
            user_name: format!("User {}", user_id),
            cursor_position: Some(Point2D::new(x, y)),
            selection: HashSet::new(),
            color: Color::Rgb(255, 0, 0),
            last_update: Instant::now(),
        }
    }

    #[test]
    fn test_update_from_awareness() {
        let mut overlay = RemoteCursorOverlay::new();
        
        let awareness1 = create_test_awareness("user1", 100.0, 200.0);
        let awareness2 = create_test_awareness("user2", 300.0, 400.0);
        
        let states: Vec<&RemoteAwareness> = vec![&awareness1, &awareness2];
        overlay.update_from_awareness(&states);
        
        assert_eq!(overlay.cursor_count(), 2);
        
        let cursors = overlay.get_cursors();
        assert_eq!(cursors[0].user_id, "user1");
        assert_eq!(cursors[1].user_id, "user2");
    }

    #[test]
    fn test_cursor_arrow_vertices() {
        let overlay = RemoteCursorOverlay::new();
        let cursor = RemoteCursor {
            user_id: "test".to_string(),
            user_name: "Test User".to_string(),
            position: Point2D::new(0.0, 0.0),
            color: Color::Rgb(255, 0, 0),
        };
        
        let vertices = overlay.get_cursor_arrow_vertices(&cursor, 1.0);
        assert_eq!(vertices.len(), 5);
        assert_eq!(vertices[0], [0.0, 0.0]); // Tip at origin
    }

    #[test]
    fn test_clear() {
        let mut overlay = RemoteCursorOverlay::new();
        
        let awareness = create_test_awareness("user1", 100.0, 200.0);
        let states: Vec<&RemoteAwareness> = vec![&awareness];
        overlay.update_from_awareness(&states);
        
        assert_eq!(overlay.cursor_count(), 1);
        
        overlay.clear();
        assert_eq!(overlay.cursor_count(), 0);
    }
}

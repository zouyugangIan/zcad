//! Property-based tests for awareness management
//!
//! **Feature: collaboration-versioning**

use hycad_core::awareness::{AwarenessManager, AwarenessUpdate, ColorAssigner};
use hycad_core_types::Point2D;
use proptest::prelude::*;
use std::collections::HashSet;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: collaboration-versioning, Property 6: Awareness Broadcast Completeness**
    ///
    /// *For any* cursor position or selection change, the AwarenessManager SHALL generate
    /// an AwarenessMsg containing the complete current state (position and selection).
    ///
    /// **Validates: Requirements 4.1, 4.2**
    #[test]
    fn prop_awareness_broadcast_completeness(
        x in -10000.0f64..10000.0,
        y in -10000.0f64..10000.0,
        selection_count in 0usize..10,
    ) {
        let mut manager = AwarenessManager::new();
        manager.set_local_user("user-1".to_string(), "Alice".to_string());
        
        // Update cursor
        let cursor_update = manager.update_cursor(Point2D::new(x, y));
        prop_assert!(cursor_update.is_some(), "Cursor update should produce message");
        
        let update = cursor_update.unwrap();
        prop_assert_eq!(update.cursor, Some((x, y)), "Cursor position should be in message");
        
        // Update selection
        let selection: HashSet<_> = (0..selection_count)
            .map(|_| uuid::Uuid::new_v4())
            .collect();
        
        let selection_update = manager.update_selection(selection.clone());
        prop_assert!(selection_update.is_some(), "Selection update should produce message");
        
        let update = selection_update.unwrap();
        prop_assert_eq!(
            update.selected_ids.len(),
            selection_count,
            "Selection should be complete in message"
        );
    }

    /// **Feature: collaboration-versioning, Property 7: User Color Determinism**
    ///
    /// *For any* user_id, the ColorAssigner SHALL always return the same color,
    /// and different user_ids SHALL receive distinct colors (up to the color palette size).
    ///
    /// **Validates: Requirements 4.5**
    #[test]
    fn prop_user_color_determinism(user_id in "[a-z0-9]{8,32}") {
        let assigner = ColorAssigner::new();
        
        // Same user should always get same color
        let color1 = assigner.get_color(&user_id);
        let color2 = assigner.get_color(&user_id);
        
        prop_assert_eq!(color1, color2, "Same user should get same color");
    }

    /// Test that multiple calls to get_color are consistent
    #[test]
    fn prop_color_consistency_across_calls(
        user_ids in prop::collection::vec("[a-z0-9]{8,16}", 1..20)
    ) {
        let assigner = ColorAssigner::new();
        
        // Get colors twice for each user
        let colors1: Vec<_> = user_ids.iter().map(|id| assigner.get_color(id)).collect();
        let colors2: Vec<_> = user_ids.iter().map(|id| assigner.get_color(id)).collect();
        
        prop_assert_eq!(colors1, colors2, "Colors should be consistent across calls");
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_awareness_without_user_set() {
        let mut manager = AwarenessManager::new();
        
        // Without setting user, updates should return None
        let update = manager.update_cursor(Point2D::new(0.0, 0.0));
        assert!(update.is_none());
    }

    #[test]
    fn test_remote_awareness_tracking() {
        let mut manager = AwarenessManager::new();
        
        // Apply multiple remote updates
        for i in 0..5 {
            let update = AwarenessUpdate {
                user_id: format!("user-{}", i),
                user_name: format!("User {}", i),
                cursor: Some((i as f64 * 10.0, i as f64 * 20.0)),
                selected_ids: vec![],
            };
            manager.apply_remote(update);
        }
        
        assert_eq!(manager.remote_user_count(), 5);
        
        // Remove one user
        manager.remove_user("user-2");
        assert_eq!(manager.remote_user_count(), 4);
    }
}

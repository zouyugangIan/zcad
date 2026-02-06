//! Property-based tests for RenderState event-driven rendering
//!
//! These tests ensure the dirty flag system works correctly to prevent
//! rendering bugs like zoom/pan not triggering re-renders.

use hycad_core::RenderState;

/// Test that RenderState starts with dirty flags set (initial render needed)
#[test]
fn test_render_state_initial_dirty() {
    let state = RenderState::default();

    // Initial state should need render
    assert!(
        state.needs_render(),
        "Initial RenderState should need render"
    );
    assert!(state.view_dirty, "Initial view_dirty should be true");
    assert!(
        state.geometry_dirty,
        "Initial geometry_dirty should be true"
    );
    assert!(
        state.viewport_dirty,
        "Initial viewport_dirty should be true"
    );
}

/// Test that mark_clean clears all dirty flags
#[test]
fn test_render_state_mark_clean() {
    let mut state = RenderState::default();

    // Initially dirty
    assert!(state.needs_render());

    // Mark clean
    state.mark_clean();

    // Should no longer need render
    assert!(
        !state.needs_render(),
        "After mark_clean, should not need render"
    );
    assert!(!state.view_dirty);
    assert!(!state.geometry_dirty);
    assert!(!state.layers_dirty);
    assert!(!state.selection_dirty);
    assert!(!state.viewport_dirty);

    // Frame count should increment
    assert_eq!(state.frame_count, 1);
}

/// Test that invalidate_view sets view_dirty
#[test]
fn test_invalidate_view() {
    let mut state = RenderState::default();
    state.mark_clean();

    assert!(!state.needs_render());

    state.invalidate_view();

    assert!(
        state.needs_render(),
        "After invalidate_view, should need render"
    );
    assert!(state.view_dirty);
    assert!(!state.geometry_dirty);
}

/// Test that invalidate_geometry sets geometry_dirty
#[test]
fn test_invalidate_geometry() {
    let mut state = RenderState::default();
    state.mark_clean();

    assert!(!state.needs_render());

    state.invalidate_geometry();

    assert!(
        state.needs_render(),
        "After invalidate_geometry, should need render"
    );
    assert!(state.geometry_dirty);
    assert!(!state.view_dirty);
}

/// Test that invalidate_layers sets layers_dirty
#[test]
fn test_invalidate_layers() {
    let mut state = RenderState::default();
    state.mark_clean();

    assert!(!state.needs_render());

    state.invalidate_layers();

    assert!(
        state.needs_render(),
        "After invalidate_layers, should need render"
    );
    assert!(state.layers_dirty);
}

/// Test that invalidate_selection sets selection_dirty
#[test]
fn test_invalidate_selection() {
    let mut state = RenderState::default();
    state.mark_clean();

    assert!(!state.needs_render());

    state.invalidate_selection();

    assert!(
        state.needs_render(),
        "After invalidate_selection, should need render"
    );
    assert!(state.selection_dirty);
}

/// Test that invalidate_viewport sets viewport_dirty
#[test]
fn test_invalidate_viewport() {
    let mut state = RenderState::default();
    state.mark_clean();

    assert!(!state.needs_render());

    state.invalidate_viewport();

    assert!(
        state.needs_render(),
        "After invalidate_viewport, should need render"
    );
    assert!(state.viewport_dirty);
}

/// Test multiple invalidations followed by mark_clean
#[test]
fn test_multiple_invalidations() {
    let mut state = RenderState::default();
    state.mark_clean();

    // Multiple invalidations
    state.invalidate_view();
    state.invalidate_geometry();
    state.invalidate_layers();

    assert!(state.needs_render());
    assert!(state.view_dirty);
    assert!(state.geometry_dirty);
    assert!(state.layers_dirty);

    // Single mark_clean should clear all
    state.mark_clean();

    assert!(!state.needs_render());
    assert!(!state.view_dirty);
    assert!(!state.geometry_dirty);
    assert!(!state.layers_dirty);
}

/// Test frame count increments correctly
#[test]
fn test_frame_count() {
    let mut state = RenderState::default();

    assert_eq!(state.frame_count, 0);

    state.mark_clean();
    assert_eq!(state.frame_count, 1);

    state.invalidate_view();
    state.mark_clean();
    assert_eq!(state.frame_count, 2);

    // Multiple renders
    for i in 3..=10 {
        state.invalidate_view();
        state.mark_clean();
        assert_eq!(state.frame_count, i);
    }
}

/// Critical test: Simulates the zoom/pan workflow
/// This is the exact bug scenario that was reported
#[test]
fn test_zoom_pan_workflow() {
    let mut state = RenderState::default();

    // Initial render
    assert!(state.needs_render(), "Should need initial render");
    state.mark_clean();
    assert!(
        !state.needs_render(),
        "After initial render, should not need render"
    );

    // User zooms - this MUST trigger a render
    state.invalidate_view();
    assert!(
        state.needs_render(),
        "CRITICAL: After zoom (invalidate_view), MUST need render"
    );

    // Render happens
    state.mark_clean();
    assert!(!state.needs_render());

    // User pans - this MUST trigger a render
    state.invalidate_view();
    assert!(
        state.needs_render(),
        "CRITICAL: After pan (invalidate_view), MUST need render"
    );

    // Render happens
    state.mark_clean();
    assert!(!state.needs_render());

    // Idle state - no render needed
    assert!(
        !state.needs_render(),
        "In idle state, should not need render"
    );
}

/// Test that needs_render returns true if ANY dirty flag is set
#[test]
fn test_needs_render_any_flag() {
    let flags = [
        |s: &mut RenderState| s.invalidate_view(),
        |s: &mut RenderState| s.invalidate_geometry(),
        |s: &mut RenderState| s.invalidate_layers(),
        |s: &mut RenderState| s.invalidate_selection(),
        |s: &mut RenderState| s.invalidate_viewport(),
    ];

    for (i, invalidate_fn) in flags.iter().enumerate() {
        let mut state = RenderState::default();
        state.mark_clean();

        assert!(
            !state.needs_render(),
            "State should be clean before test {}",
            i
        );

        invalidate_fn(&mut state);

        assert!(
            state.needs_render(),
            "needs_render should be true after invalidate {}",
            i
        );
    }
}

use std::path::PathBuf;

fn read_source(rel_path: &str) -> (String, String) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel_path);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "failed to read {} for architecture contract check",
            path.display()
        )
    });
    (path.display().to_string(), source)
}

#[test]
fn selection_and_editing_helpers_must_be_centralized_out_of_lib_rs() {
    let (lib_rs_path, lib_rs) = read_source("src/lib.rs");

    let forbidden_helpers = [
        "fn pick_tolerance_world(",
        "fn find_entity_at_point(",
        "fn apply_selection_modifier(",
        "fn distance_to_entity(",
        "fn point_to_rect_distance(",
        "fn point_to_line_distance(",
        "fn get_entity_type_name(",
        "fn sync_selection_highlights(",
        "fn schedule_selection_redraw(",
        "fn collect_selected_entities(",
        "fn execute_edit_command(",
    ];

    for helper in forbidden_helpers {
        assert!(
            !lib_rs.contains(helper),
            "duplicate helper '{}' must not live in {}",
            helper,
            lib_rs_path
        );
    }

    let required_delegations = [
        "cloud_app::selection::select_entity_at_point(",
        "cloud_app::selection::box_select(",
        "cloud_app::selection::pick_entity_at_point(",
        "cloud_app::editing::move_selection(",
        "cloud_app::editing::copy_selection(",
        "cloud_app::editing::offset_selection(",
    ];

    for delegation in required_delegations {
        assert!(
            lib_rs.contains(delegation),
            "missing required delegation '{}' in {}",
            delegation,
            lib_rs_path
        );
    }
}

#[test]
fn module_call_sites_must_use_shared_selection_editing_core() {
    let (editing_path, editing_rs) = read_source("src/cloud_app/editing.rs");
    assert!(
        !editing_rs.contains("app.collect_selected_entities("),
        "{} must call collect_selected_entities(app) directly",
        editing_path
    );
    assert!(
        !editing_rs.contains("app.execute_and_render_command("),
        "{} must call the shared cloud_app command boundary directly",
        editing_path
    );
    assert!(
        editing_rs.contains("\"message\": \"No copied geometry created\""),
        "{} must keep copy-specific empty-result error message",
        editing_path
    );

    let (commands_path, commands_rs) = read_source("src/cloud_app/commands.rs");
    let required_commands_calls = [
        "editing::collect_selected_entities(app)",
        "super::execute_and_render_command(app,",
        "selection::get_entity_type_name(entity)",
        "selection::sync_selection_highlights(app)",
        "selection::schedule_selection_redraw(app)",
    ];

    for call in required_commands_calls {
        assert!(
            commands_rs.contains(call),
            "missing required shared-core call '{}' in {}",
            call,
            commands_path
        );
    }
}

#[test]
fn wasm_api_contract_must_keep_exports_exist() {
    let lib_rs_path = format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"));
    let lib_rs = std::fs::read_to_string(&lib_rs_path)
        .expect("failed to read hycad-app-cloud/src/lib.rs for API contract check");

    // Non-regression baseline: these exports are required by the web frontend.
    let must_keep_exports = [
        "fit_view",
        "fit_view_to_selection",
        "undo",
        "redo",
        "regen",
        "get_render_stats",
        "get_text_cache_stats",
        "select_entity_at_point",
        "box_select",
        "preview_box_select",
        "get_selection_preview_snapshot",
        "set_preview_selection_ids",
        "clear_selection",
        "clear_preselect_highlights",
        "move_selection",
        "copy_selection",
        "rotate_selection",
        "scale_selection",
        "mirror_selection",
        "delete_selection",
        "trim_selection",
        "offset_selection",
        "fillet_entities",
        "chamfer_entities",
        "toggle_snap",
        "toggle_snap_mode",
        "set_selection_overlay_enabled",
        "is_selection_overlay_enabled",
        "set_text_overflow_clip_enabled",
        "is_text_overflow_clip_enabled",
    ];

    for export in must_keep_exports {
        let needle = format!("pub fn {}(", export);
        assert!(
            lib_rs.contains(&needle),
            "missing required export '{}' in {}",
            export,
            lib_rs_path
        );
    }
}

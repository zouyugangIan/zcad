fn read_cloud_lib_rs() -> (String, String) {
    let lib_rs_path = format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"));
    let lib_rs = std::fs::read_to_string(&lib_rs_path)
        .expect("failed to read hycad-app-cloud/src/lib.rs for API contract check");
    (lib_rs_path, lib_rs)
}

fn extract_fn_scope<'a>(source: &'a str, fn_name: &str) -> Option<&'a str> {
    let start_needle = format!("pub fn {}(", fn_name);
    let start = source.find(&start_needle)?;
    let remaining = &source[start..];
    let next_fn = remaining
        .match_indices("\n    pub fn ")
        .map(|(index, _)| index)
        .find(|index| *index > 0)
        .unwrap_or(remaining.len());

    Some(&remaining[..next_fn])
}

#[test]
fn wasm_api_contract_must_keep_exports_exist() {
    let (lib_rs_path, lib_rs) = read_cloud_lib_rs();

    // Non-regression baseline: these exports are required by the web frontend.
    let must_keep_exports = [
        "fit_view",
        "fit_view_to_selection",
        "undo",
        "redo",
        "regen",
        "get_render_stats",
        "get_geometry_info_contract",
        "get_render_stats_contract",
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

#[test]
fn wasm_api_contract_must_expose_schema_and_build_fields_in_key_getters() {
    let (lib_rs_path, lib_rs) = read_cloud_lib_rs();

    for fn_name in ["get_geometry_info", "get_render_stats"] {
        let function_scope = extract_fn_scope(&lib_rs, fn_name).unwrap_or_else(|| {
            panic!(
                "failed to locate function '{}' when checking API metadata in {}",
                fn_name, lib_rs_path
            )
        });

        assert!(
            function_scope.contains("\"schema_version\": API_SCHEMA_VERSION"),
            "function '{}' must include schema_version in {}",
            fn_name,
            lib_rs_path
        );
        assert!(
            function_scope.contains("\"build_id\": API_BUILD_ID"),
            "function '{}' must include build_id in {}",
            fn_name,
            lib_rs_path
        );
    }
}

use std::path::PathBuf;

fn read_cloud_lib_rs() -> (String, String) {
    let lib_rs_path = format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"));
    let lib_rs = std::fs::read_to_string(&lib_rs_path)
        .expect("failed to read hycad-app-cloud/src/lib.rs for API contract check");
    (lib_rs_path, lib_rs)
}

fn read_wasm_api_sources() -> Vec<(String, String)> {
    let mut sources = Vec::new();
    let mut files = Vec::new();

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    files.push(manifest_dir.join("src/lib.rs"));

    let wasm_api_dir = manifest_dir.join("src/wasm_api");
    if wasm_api_dir.exists() {
        let mut wasm_api_files: Vec<_> = std::fs::read_dir(&wasm_api_dir)
            .expect("failed to list hycad-app-cloud/src/wasm_api")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
            .collect();
        wasm_api_files.sort();
        files.extend(wasm_api_files);
    }

    for path in files {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("failed to read {} for API contract check", path.display()));
        sources.push((path.display().to_string(), source));
    }

    sources
}

fn export_exists_in_sources(sources: &[(String, String)], export: &str) -> bool {
    let needle = format!("pub fn {}(", export);
    sources.iter().any(|(_, source)| source.contains(&needle))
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
    let sources = read_wasm_api_sources();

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
        "pick_entities_at_point",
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
        "set_text_display_mode",
        "is_text_overflow_clip_enabled",
    ];

    for export in must_keep_exports {
        assert!(
            export_exists_in_sources(&sources, export),
            "missing required export '{}' in src/lib.rs or src/wasm_api/*.rs",
            export,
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

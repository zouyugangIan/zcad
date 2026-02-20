#[test]
fn frontend_module_smoke_checks_legacy_registry_and_imports() {
    let root = env!("CARGO_MANIFEST_DIR");
    let index_path = format!("{}/index.html", root);
    let index_html =
        std::fs::read_to_string(&index_path).expect("failed to read hycad-app-cloud/index.html");

    let required_modules = [
        "web/modules/command_state.js",
        "web/modules/event_bus.js",
        "web/modules/feature_flags.js",
        "web/modules/hud.js",
        "web/modules/input.js",
        "web/modules/selection.js",
    ];
    for module in required_modules {
        let full_path = format!("{}/{}", root, module);
        assert!(
            std::path::Path::new(&full_path).exists(),
            "missing frontend module: {}",
            full_path
        );
    }

    assert!(
        index_html.contains("createFeatureFlagRegistry"),
        "index must use unified feature flag registry"
    );
    assert!(
        index_html.contains("set_text_overflow_clip_enabled"),
        "index must wire text overflow clip runtime flag"
    );
    assert!(
        !index_html.contains("function parseFeatureFlagBoolean("),
        "legacy inline flag parsing should be removed"
    );
    assert!(
        index_html.contains("accept=\".dxf,.DXF,application/dxf,application/x-dxf\""),
        "file input accept filter should be constrained to DXF"
    );
    assert!(
        index_html.contains("plugin:dialog|open"),
        "desktop runtime should use tauri dialog open API for DXF selection"
    );
    assert!(
        index_html.contains("filters: [{ name: \"DXF\", extensions: [\"dxf\"] }]"),
        "desktop runtime should enforce DXF extension filter"
    );
}

#[test]
fn frontend_module_smoke_checks_unified_next_frontend_layout() {
    let workspace_root = format!("{}/..", env!("CARGO_MANIFEST_DIR"));
    let required_paths = [
        "apps/hycad-web-ui/app/page.tsx",
        "apps/hycad-web-ui/next.config.mjs",
        "apps/hycad-web-ui/src/cad-runtime/CadRuntime.ts",
        "apps/hycad-web-ui/src/cad-runtime/tauriRuntime.ts",
        "apps/hycad-desktop-tauri/src-tauri/tauri.conf.json",
        "apps/hycad-desktop-tauri/src-tauri/capabilities/default.json",
    ];

    for relative in required_paths {
        let full = format!("{}/{}", workspace_root, relative);
        assert!(
            std::path::Path::new(&full).exists(),
            "missing unified frontend artifact: {}",
            full
        );
    }

    let page =
        std::fs::read_to_string(format!("{}/apps/hycad-web-ui/app/page.tsx", workspace_root))
            .expect("failed to read app/page.tsx");

    assert!(
        page.contains("data-testid=\"legacy-ui-frame\""),
        "next entry page should render the legacy iframe marker"
    );
    assert!(
        page.contains("src=\"/legacy/index.html\""),
        "next entry page should load legacy cloud ui entry"
    );

    let sync_script = std::fs::read_to_string(format!(
        "{}/apps/hycad-web-ui/scripts/sync-legacy-cloud-ui.cjs",
        workspace_root
    ))
    .expect("failed to read sync-legacy-cloud-ui.cjs");
    assert!(
        sync_script.contains("hycad-app-cloud"),
        "legacy sync script should copy assets from hycad-app-cloud"
    );
}

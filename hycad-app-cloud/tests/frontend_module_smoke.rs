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
        !index_html.contains("fonts.googleapis.com"),
        "legacy entry must not depend on external Google Fonts stylesheets under CSP"
    );
    assert!(
        !index_html.contains("fonts.gstatic.com"),
        "legacy entry must not preconnect external font CDNs under CSP"
    );
    assert!(
        index_html.contains("accept=\".dxf,.DXF,application/dxf,application/x-dxf\""),
        "file input accept filter should be constrained to DXF"
    );
    assert!(
        index_html.contains("__HYCAD_LEGACY_COMPAT_WINDOW__"),
        "legacy entry must expose compatibility window metadata for deprecation governance"
    );
    assert!(
        index_html.contains("[legacy-compat]"),
        "legacy entry must emit compatibility/deprecation notice logs"
    );
    assert!(
        index_html.contains("data-testid=\"legacy-compat-banner\""),
        "legacy entry must render a compatibility banner for migration visibility"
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
fn frontend_module_smoke_checks_unified_react_vite_frontend_layout() {
    let workspace_root = format!("{}/..", env!("CARGO_MANIFEST_DIR"));
    let required_paths = [
        "apps/hycad-web-ui/index.html",
        "apps/hycad-web-ui/vite.config.ts",
        "apps/hycad-web-ui/src/main.tsx",
        "apps/hycad-web-ui/src/App.tsx",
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

    let app = std::fs::read_to_string(format!("{}/apps/hycad-web-ui/src/App.tsx", workspace_root))
        .expect("failed to read src/App.tsx");
    let web_index_html =
        std::fs::read_to_string(format!("{}/apps/hycad-web-ui/index.html", workspace_root))
            .expect("failed to read apps/hycad-web-ui/index.html");

    assert!(
        app.contains("data-testid=\"legacy-ui-frame\""),
        "react app shell should render the legacy iframe marker"
    );
    assert!(
        app.contains("src={LEGACY_COMPAT_SRC}"),
        "react app shell should route legacy through explicit compatibility source"
    );
    assert!(
        app.contains("?compat=1&source=unified-shell"),
        "legacy compatibility entry should include deprecation tracking query params"
    );
    assert!(
        app.contains("createRuntime"),
        "react app shell should initialize runtime adapter"
    );
    assert!(
        !web_index_html.contains("fonts.googleapis.com"),
        "canonical frontend entry must avoid external Google Fonts stylesheets under CSP"
    );

    let package_json =
        std::fs::read_to_string(format!("{}/apps/hycad-web-ui/package.json", workspace_root))
            .expect("failed to read package.json");
    assert!(
        package_json.contains("vite --host 127.0.0.1 --port 3000"),
        "frontend dev script should use vite with fixed port for tauri integration"
    );
    assert!(
        package_json.contains("\"sync:legacy\""),
        "frontend scripts should retain legacy asset sync step"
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

#[test]
fn frontend_module_smoke_checks_gl_selection_rollback_not_overridden() {
    let root = env!("CARGO_MANIFEST_DIR");
    let index_path = format!("{}/index.html", root);
    let index_html =
        std::fs::read_to_string(&index_path).expect("failed to read hycad-app-cloud/index.html");

    assert!(
        index_html.contains("featureFlagRegistry.apply(\"selectionOverlay\", false);"),
        "GL fallback must force selection overlay rollback"
    );
    assert!(
        index_html.contains("featureFlagRegistry.apply(\"selectionWorker\", false);"),
        "GL fallback must force selection worker rollback"
    );
    assert!(
        index_html.contains("import * as hycadWasmModule from \"./pkg/hycad_app_cloud.js\";"),
        "frontend init must keep wasm namespace import for optional export probing"
    );
    assert!(
        index_html.contains("typeof hycadWasmModule.get_renderer_backend === \"function\""),
        "frontend init must probe get_renderer_backend export dynamically for backward compatibility"
    );
    assert!(
        index_html.contains("String(getRendererBackend(app) || \"Unknown\")"),
        "frontend init must query actual renderer backend when export is available"
    );
    assert!(
        index_html.contains("backendPreference === \"gl\" || actualBackendNormalized === \"gl\""),
        "selection rollback must trigger on actual GL backend, not only backend preference"
    );

    assert!(
        index_html.contains("featureFlagRegistry.get(\"selectionOverlay\")"),
        "selection overlay rollout must read effective registry state"
    );
    assert!(
        index_html.contains("featureFlagRegistry.get(\"selectionWorker\")"),
        "selection worker rollout must read effective registry state"
    );
    assert!(
        index_html.contains("featureFlagRegistry.get(\"textOverflowClip\")"),
        "text overflow rollout must read effective registry state"
    );

    assert!(
        !index_html.contains("applyFeatureFlag(\n            \"selectionOverlay\",\n            runtimeFeatureFlags.selectionOverlay,"),
        "selection overlay rollout must not reuse stale runtime snapshot values"
    );
    assert!(
        !index_html.contains("applyFeatureFlag(\n            \"selectionWorker\",\n            runtimeFeatureFlags.selectionWorker,"),
        "selection worker rollout must not reuse stale runtime snapshot values"
    );
    assert!(
        !index_html.contains("applyFeatureFlag(\n            \"textOverflowClip\",\n            runtimeFeatureFlags.textOverflowClip,"),
        "text overflow rollout must not reuse stale runtime snapshot values"
    );
}

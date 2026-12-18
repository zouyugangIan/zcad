#[test]
fn frontend_module_smoke_checks_command_workspace_registry_and_imports() {
    let root = env!("CARGO_MANIFEST_DIR");
    let index_path = format!("{}/index.html", root);
    let index_html =
        std::fs::read_to_string(&index_path).expect("failed to read hycad-app-cloud/index.html");
    let input_module = std::fs::read_to_string(format!("{}/web/modules/input.js", root))
        .expect("failed to read web/modules/input.js");
    let drawing_open = std::fs::read_to_string(format!("{}/web/modules/drawing_open.js", root))
        .expect("failed to read web/modules/drawing_open.js");

    let required_modules = [
        "web/modules/command_ui.js",
        "web/modules/event_bus.js",
        "web/modules/feature_flags.js",
        "web/modules/hud.js",
        "web/modules/input.js",
        "web/modules/selection.js",
        "web/modules/wasm_value.js",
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
        index_html.contains("normalizeWasmValue(parsed?.info ?? app.get_geometry_info())"),
        "workspace must normalize geometry info from both the parser worker and the main thread"
    );
    assert!(
        !index_html.contains("function parseFeatureFlagBoolean("),
        "command workspace inline flag parsing should be removed"
    );
    assert!(
        !index_html.contains("fonts.googleapis.com"),
        "command workspace must not depend on external Google Fonts stylesheets under CSP"
    );
    assert!(
        !index_html.contains("fonts.gstatic.com"),
        "command workspace must not preconnect external font CDNs under CSP"
    );
    assert!(
        !index_html.contains("raw.githubusercontent.com"),
        "CAD fonts must come from the verified bundle or explicit runtime registration"
    );
    assert!(
        !index_html.contains("WASM_FONT_BINARY_URLS"),
        "command workspace must not restore mutable runtime font URL registries"
    );
    assert!(
        input_module.contains("export function clientToCanvasPoint")
            && input_module.contains("backingWidth / cssWidth")
            && input_module.contains("backingHeight / cssHeight"),
        "input module must own CSS-to-backing-store coordinate conversion"
    );
    assert!(
        index_html.contains("clientToCanvasPoint(")
            && index_html.contains("cssDeltaToCanvasDelta(")
            && index_html.contains("wheelDeltaInPixels("),
        "command workspace input handlers must use the shared canvas coordinate adapter"
    );
    assert!(
        !index_html.contains("const dpr = window.devicePixelRatio || 1;"),
        "command workspace handlers must not bypass actual canvas backing-store ratios"
    );
    assert!(
        index_html.contains("accept=\".dwg,.dxf,application/dxf,application/x-dxf\""),
        "file input must accept DWG and DXF drawings"
    );
    assert!(
        index_html.contains("id=\"ribbon-toolbar\"")
            && index_html.contains("id=\"command-input\"")
            && index_html.contains("id=\"cad-canvas\""),
        "canonical command workspace must retain ribbon, command line, and CAD viewport"
    );
    assert!(
        !index_html.contains("__HYCAD_COMPAT_WINDOW__")
            && !index_html.contains("[compat-shell]")
            && !index_html.contains("data-testid=\"compat-shell-banner\""),
        "retired compatibility metadata and banner must not remain in the canonical workspace"
    );
    assert!(
        index_html.contains("plugin:dialog|open"),
        "desktop runtime should use the Tauri dialog open API for drawing selection"
    );
    assert!(
        index_html.contains("filters: [DRAWING_FILTER]")
            && drawing_open.contains("extensions: [\"dwg\", \"dxf\"]"),
        "desktop runtime must use the shared DWG and DXF filter"
    );
}

#[test]
fn frontend_module_smoke_checks_unified_react_vite_frontend_layout() {
    let workspace_root = format!("{}/..", env!("CARGO_MANIFEST_DIR"));
    let required_paths = [
        "apps/hycad-web-ui/index.html",
        "apps/hycad-web-ui/vite.config.ts",
        "apps/hycad-web-ui/src/main.ts",
        "apps/hycad-web-ui/src/RenderTestApp.tsx",
        "apps/hycad-web-ui/src/render-test-main.tsx",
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

    let app = std::fs::read_to_string(format!("{}/apps/hycad-web-ui/src/main.ts", workspace_root))
        .expect("failed to read src/main.ts");
    let render_test_app = std::fs::read_to_string(format!(
        "{}/apps/hycad-web-ui/src/RenderTestApp.tsx",
        workspace_root
    ))
    .expect("failed to read src/RenderTestApp.tsx");
    let web_index_html =
        std::fs::read_to_string(format!("{}/apps/hycad-web-ui/index.html", workspace_root))
            .expect("failed to read apps/hycad-web-ui/index.html");

    assert!(
        app.contains("window.location.replace(COMMAND_WORKSPACE_SRC)"),
        "distribution entry should route to the canonical command workspace"
    );
    assert!(
        app.contains("./workspace/index.html?source=canonical-workspace"),
        "default entry should target the packaged command workspace"
    );
    assert!(
        app.contains("surface")
            && app.contains("render-test")
            && app.contains("import(\"./render-test-main\")"),
        "render diagnostics must require an explicit test-surface query"
    );
    assert!(
        render_test_app.contains("data-testid=\"render-test-shell\"")
            && render_test_app.contains("./workspace/index.html?source=render-test-return"),
        "diagnostic surface must be clearly marked and link back to the command workspace"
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
        package_json.contains("\"sync:workspace\""),
        "frontend scripts should materialize command workspace assets"
    );
    assert!(
        package_json.contains("@fontsource-variable/inter")
            && package_json.contains("@fontsource-variable/noto-sans-sc"),
        "canonical frontend must pin the Latin and Simplified Chinese Fontsource packages"
    );

    let sync_script = std::fs::read_to_string(format!(
        "{}/apps/hycad-web-ui/scripts/sync-workspace-assets.cjs",
        workspace_root
    ))
    .expect("failed to read sync-workspace-assets.cjs");
    assert!(
        sync_script.contains("hycad-app-cloud"),
        "workspace sync script should copy assets from hycad-app-cloud"
    );
    assert!(
        sync_script.contains("materializeFontsourceBundle")
            && sync_script.contains("ui-fonts/fontsource.css"),
        "workspace sync must materialize same-origin Fontsource assets"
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

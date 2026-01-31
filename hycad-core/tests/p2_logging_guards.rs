use std::path::PathBuf;

fn load_index_html() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("hycad-app-cloud")
        .join("index.html");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("Failed to read {}: {}", path.display(), err))
}

#[test]
fn p2_wheel_logging_is_debug_gated() {
    let html = load_index_html();

    assert!(
        html.contains("const DEBUG_LOG"),
        "Expected DEBUG_LOG toggle in index.html"
    );
    assert!(
        html.contains("DEBUG_LOG = false"),
        "Expected DEBUG_LOG to default to false"
    );
    assert!(
        html.contains("function debugLog"),
        "Expected debugLog helper in index.html"
    );
    assert!(
        html.contains("debugLog(\"Wheel event"),
        "Expected wheel logging to go through debugLog"
    );
    assert!(
        !html.contains("console.log(\"Wheel event"),
        "Wheel logging should not use console.log directly"
    );
}

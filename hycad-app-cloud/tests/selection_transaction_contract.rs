use std::path::PathBuf;

fn read_selection_source() -> (String, String) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/cloud_app/selection.rs");
    let source = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "failed to read {} for selection transaction contract check",
            path.display()
        )
    });
    (path.display().to_string(), source)
}

#[test]
fn selection_transaction_shape_and_entrypoints_must_stay_unified() {
    let (path, source) = read_selection_source();

    let required_tx_fields = [
        "pub op: SelectionTransactionOp",
        "pub modifier: SelectionModifier",
        "pub ids: Vec<hycad_core_types::EntityId>",
        "pub mode: SelectionTransactionMode",
        "pub source: SelectionTransactionSource",
        "pub generation: Option<u64>",
        "pub clear_on_no_hit: bool",
    ];

    for field in required_tx_fields {
        assert!(
            source.contains(field),
            "missing transaction field '{}' in {}",
            field,
            path
        );
    }

    let required_entrypoints = [
        "pub fn select_entity_at_point(",
        "pub fn box_select(",
        "pub fn preview_box_select(",
        "pub fn set_preview_selection_ids(",
        "pub fn clear_selection(",
    ];

    for function in required_entrypoints {
        assert!(
            source.contains(function),
            "missing selection entrypoint '{}' in {}",
            function,
            path
        );
    }

    let tx_call_sites = source.matches("SelectionTransaction {").count();
    assert!(
        tx_call_sites >= 5,
        "expected >=5 SelectionTransaction call sites in {}, got {}",
        path,
        tx_call_sites
    );
}

#[test]
fn selection_result_schema_contract_must_include_reason_and_clear_policy_fields() {
    let (path, source) = read_selection_source();

    let required_fields = [
        "\"result_schema_version\": \"selection.v1\"",
        "\"reason_code\":",
        "\"clear_on_no_hit\":",
        "\"mode\":",
        "\"source\":",
    ];

    for field in required_fields {
        assert!(
            source.contains(field),
            "missing selection result contract field '{}' in {}",
            field,
            path
        );
    }
}

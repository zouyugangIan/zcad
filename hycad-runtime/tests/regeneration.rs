use hycad_runtime::{
    CadRuntime, OutcomeKind, ProjectionUpdate,
    doc::{Common, Drawing, EntityKind, Space, Table, TableCell},
    geom::Vec2,
};
use serde_json::json;

fn add_line(runtime: &mut CadRuntime, y: f64) {
    runtime
        .execute("line", &json!({"points":[[0.,y],[10.,y]]}))
        .unwrap();
}

fn assert_full_refresh_once(runtime: &mut CadRuntime) {
    let Some(ProjectionUpdate::Replace(geometry)) = runtime.take_projection().unwrap() else {
        panic!("display refresh must rebuild the complete projection");
    };
    assert_eq!(geometry.entities.len(), 1);
    assert!(runtime.take_projection().unwrap().is_none());
}

#[test]
fn regen_button_and_text_rebuild_projection_without_editing_history() {
    let mut runtime = CadRuntime::new();
    add_line(&mut runtime, 0.);
    add_line(&mut runtime, 5.);
    assert!(runtime.undo().unwrap());
    runtime.take_projection().unwrap();

    let drawing = runtime.drawing().unwrap().clone();
    let view = runtime.view().unwrap();
    let undo = runtime.undo_description();
    let redo = runtime.redo_description();
    let outcome = runtime.start("RE").unwrap();
    assert!(outcome.success);
    assert!(matches!(outcome.kind, OutcomeKind::StateChanged));
    assert_full_refresh_once(&mut runtime);

    let revision = outcome.revision;
    let outcome = runtime.text("RE").unwrap();
    assert_eq!(outcome.revision, revision);
    assert_full_refresh_once(&mut runtime);
    let outcome = runtime.text("").unwrap();
    assert_eq!(outcome.revision, revision);
    assert_full_refresh_once(&mut runtime);

    for command in ["regen", "regenall", "redraw"] {
        let outcome = runtime.execute(command, &json!({})).unwrap();
        assert!(outcome.success);
        assert!(matches!(outcome.kind, OutcomeKind::StateChanged));
        assert_eq!(outcome.revision, revision);
        assert_full_refresh_once(&mut runtime);
        assert_eq!(runtime.drawing().unwrap(), &drawing);
        assert_eq!(runtime.view().unwrap(), view);
        assert_eq!(runtime.undo_description(), undo);
        assert_eq!(runtime.redo_description(), redo);
    }

    assert!(runtime.redo().unwrap());
    assert_eq!(runtime.drawing().unwrap().model.len(), 2);
}

#[test]
fn camera_and_selection_updates_keep_the_existing_projection() {
    let mut runtime = CadRuntime::new();
    add_line(&mut runtime, 0.);
    runtime.take_projection().unwrap();

    runtime
        .set_viewport(1200., 800., Vec2::ZERO, 100., 0.)
        .unwrap();
    runtime.execute("pan", &json!({"delta":[2.,3.]})).unwrap();
    runtime.execute("zoom.extents", &json!({})).unwrap();
    runtime.zoom_about(2., Vec2::ZERO).unwrap();
    assert!(runtime.take_projection().unwrap().is_none());

    // OSNAP uses CADCraft touch() too. That redraw request must not rebuild
    // geometry, just as camera input must not.
    runtime.execute("osnap", &json!({"on":false})).unwrap();
    assert!(runtime.take_projection().unwrap().is_none());

    runtime.start("selectall").unwrap();
    assert_eq!(runtime.selection().len(), 1);
    assert!(runtime.take_projection().unwrap().is_none());
    runtime.cancel().unwrap();
    assert!(runtime.take_projection().unwrap().is_none());
    runtime.catalog();
    runtime.prompt();
    assert!(runtime.take_projection().unwrap().is_none());
}

#[test]
fn normal_edits_still_use_incremental_projection_updates() {
    let mut runtime = CadRuntime::new();
    add_line(&mut runtime, 0.);
    runtime.take_projection().unwrap();
    add_line(&mut runtime, 5.);
    let Some(ProjectionUpdate::Delta(delta)) = runtime.take_projection().unwrap() else {
        panic!("ordinary edits must not request a full display regeneration");
    };
    assert_eq!(delta.added.len(), 1);
    assert!(delta.modified.is_empty());
    assert!(delta.removed.is_empty());
}

#[test]
fn regen_that_recalculates_table_cells_still_rebuilds_the_entire_projection() {
    let mut drawing = Drawing::new_metric();
    let table = drawing
        .add(
            &Space::Model,
            Common::default(),
            EntityKind::Table(Table {
                col_widths: vec![10.],
                row_heights: vec![5.],
                cells: vec![vec![TableCell {
                    text: "stale".into(),
                    formula: Some("=1+1".into()),
                    ..TableCell::default()
                }]],
                ..Table::default()
            }),
        )
        .unwrap();
    let bytes = cadcraft_io::write_dxf(&drawing);

    for entry_point in ["button", "text", "execute"] {
        let mut runtime = CadRuntime::new();
        runtime.open_dxf(&bytes, "stale-table.dxf").unwrap();
        let EntityKind::Table(before) = &runtime.drawing().unwrap().entity(table).unwrap().kind
        else {
            panic!("table did not survive the DXF round trip");
        };
        assert_eq!(before.cells[0][0].text, "stale");
        add_line(&mut runtime, 10.);
        runtime.undo().unwrap();
        runtime.take_projection().unwrap();
        let undo = runtime.undo_description();
        let redo = runtime.redo_description();

        let outcome = match entry_point {
            "button" => runtime.start("RE"),
            "text" => runtime.text("RE"),
            _ => runtime.execute("regen", &json!({})),
        }
        .unwrap();
        assert!(matches!(outcome.kind, OutcomeKind::Committed));
        let EntityKind::Table(after) = &runtime.drawing().unwrap().entity(table).unwrap().kind
        else {
            panic!("regeneration removed the table");
        };
        assert_eq!(after.cells[0][0].text, "2");
        assert!(matches!(
            runtime.take_projection().unwrap(),
            Some(ProjectionUpdate::Replace(_))
        ));
        assert!(runtime.take_projection().unwrap().is_none());
        assert_eq!(runtime.undo_description(), undo);
        assert_eq!(runtime.redo_description(), redo);
        assert!(runtime.redo().unwrap());
    }
}

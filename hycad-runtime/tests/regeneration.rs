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

    for command in ["regen", "regenall"] {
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
fn redraw_refreshes_only_the_frame_and_can_run_transparently() {
    let mut runtime = CadRuntime::new();
    add_line(&mut runtime, 0.);
    runtime.take_projection().unwrap();
    let view = runtime.view().unwrap();
    let undo = runtime.undo_description();
    runtime.start("LINE").unwrap();
    let prompt = runtime.prompt();

    let outcome = runtime.text("'REDRAW").unwrap();
    assert!(outcome.success);
    assert_eq!(outcome.prompt, prompt);
    assert!(matches!(
        runtime.take_projection().unwrap(),
        Some(ProjectionUpdate::Redraw)
    ));
    assert!(runtime.take_projection().unwrap().is_none());
    assert_eq!(runtime.view().unwrap(), view);
    assert_eq!(runtime.undo_description(), undo);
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

#[test]
fn linetype_projection_respects_layer_and_entity_scale_on_open_and_regen() {
    use hycad_core_types::Entity;
    use hycad_runtime::doc::{Line, Linetype};

    let mut drawing = Drawing::new_metric();
    drawing
        .linetypes
        .push(Linetype::simple("TESTDASH", "", &[4., -2.]));
    drawing
        .layers
        .iter_mut()
        .find(|layer| layer.name == "0")
        .unwrap()
        .linetype = "TESTDASH".into();
    drawing.header.set_f64("LTSCALE", 2.0);
    let owner = drawing
        .add(
            &Space::Model,
            Common {
                ltscale: 0.25,
                ..Common::default()
            },
            EntityKind::Line(Line {
                a: Vec2::ZERO.to3(0.0),
                b: Vec2::new(9.0, 0.0).to3(0.0),
            }),
        )
        .unwrap();
    let source = cadcraft_io::write_dxf(&drawing);
    let (snapshot, initial) = hycad_runtime::parse_snapshot(&source).unwrap();
    let dash_ranges = |geometry: &hycad_core_types::GeometryData| {
        geometry
            .entities
            .iter()
            .map(|entity| {
                assert_eq!(hycad_runtime::handle(entity.id()), Some(owner));
                let Entity::Polyline { points, .. } = entity else {
                    panic!("expected CADCraft dash runs");
                };
                (points[0].x, points.last().unwrap().x)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(dash_ranges(&initial), vec![(0., 2.), (3., 5.), (6., 8.)]);

    let mut runtime = CadRuntime::new();
    let reopened = runtime.open_snapshot(&snapshot, "pattern.dxf").unwrap();
    assert_eq!(dash_ranges(&reopened), dash_ranges(&initial));
    runtime.zoom_about(500.0, Vec2::new(4., 0.)).unwrap();
    assert!(runtime.take_projection().unwrap().is_none());
    runtime.start("REA").unwrap();
    let Some(ProjectionUpdate::Replace(regenerated)) = runtime.take_projection().unwrap() else {
        panic!("expected a full display rebuild");
    };
    assert_eq!(dash_ranges(&regenerated), dash_ranges(&initial));
    assert_eq!(
        runtime
            .drawing()
            .unwrap()
            .entity(owner)
            .unwrap()
            .common
            .ltscale,
        0.25
    );
}

#[test]
fn legacy_solid_hatch_retains_its_island_when_opened_and_regenerated() {
    use hycad_core_types::Entity;

    let bytes = include_bytes!("../../docs/hatch_samples/hole_rect.dxf");
    let mut runtime = CadRuntime::new();
    runtime.open_dxf(bytes, "hole_rect.dxf").unwrap();
    let drawing = runtime.drawing().unwrap();
    assert_eq!(drawing.model.len(), 1);
    let EntityKind::Hatch(hatch) = &drawing.model.iter().next().unwrap().kind else {
        panic!("expected a solid hatch");
    };
    assert!(hatch.solid);
    assert_eq!(hatch.loops.len(), 2);

    for refresh in [None, Some("RE")] {
        if let Some(command) = refresh {
            assert!(runtime.start(command).unwrap().success);
        }
        let Some(ProjectionUpdate::Replace(geometry)) = runtime.take_projection().unwrap() else {
            panic!("expected the hatch display projection");
        };
        let covered_area: f64 = geometry
            .entities
            .iter()
            .map(|entity| {
                let Entity::Solid {
                    point1,
                    point2,
                    point3,
                    point4,
                    ..
                } = entity
                else {
                    panic!("expected a fill triangle");
                };
                assert_eq!(point3, point4);
                let a = Vec2::new(point2.x - point1.x, point2.y - point1.y);
                let b = Vec2::new(point3.x - point1.x, point3.y - point1.y);
                a.cross(b).abs() / 2.0
            })
            .sum();
        assert!((covered_area - (120.0 * 80.0 - 50.0 * 30.0)).abs() < 1e-6);
    }
}

#[test]
fn legacy_spline_hatch_without_edge_counts_projects_pattern_lines() {
    let bytes = include_bytes!("../../docs/hatch_samples/spline_boundary.dxf");
    let mut runtime = CadRuntime::new();
    runtime.open_dxf(bytes, "spline_boundary.dxf").unwrap();
    let geometry = runtime.geometry().unwrap();
    assert!(geometry.entities.iter().any(|entity| matches!(
        entity,
        hycad_core_types::Entity::Polyline { points, .. } if points.len() > 1
    )));
}

#[test]
fn a_saved_view_is_restored_without_changing_drawing_history() {
    let mut runtime = CadRuntime::new();
    add_line(&mut runtime, 0.);
    runtime
        .execute(
            "view.set",
            &json!({ "center": [4., 2.], "height": 3.0, "twist": 15.0 }),
        )
        .unwrap();
    let view = runtime.view().unwrap();
    let before = runtime.drawing().unwrap().clone();
    let exported = runtime.export_dxf().unwrap();
    assert_eq!(runtime.drawing().unwrap(), &before);

    let mut reopened = CadRuntime::new();
    reopened.open_dxf(&exported, "saved-view.dxf").unwrap();
    let restored = reopened.view().unwrap();
    assert!(restored.center.dist(view.center) < 1e-10);
    assert!((restored.height - view.height).abs() < 1e-10);
    assert!((restored.twist - view.twist).abs() < 1e-10);
    assert!(!reopened.can_undo());
}

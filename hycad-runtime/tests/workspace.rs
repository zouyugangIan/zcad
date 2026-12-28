use hycad_runtime::{CadRuntime, ProjectionUpdate, SavePurpose, doc, geom::Vec2, handle};
use serde_json::json;
fn line(r: &mut CadRuntime, a: [f64; 2], b: [f64; 2]) -> String {
    r.execute("line", &json!({"points":[a,b]})).unwrap().result["handles"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn receipt_requires_original_tab_version_and_confirmed_save() {
    let mut a = CadRuntime::new();
    let mut b = a.new_tab();
    for r in [&mut a, &mut b] {
        line(r, [0., 0.], [10., 0.]);
    }
    let wrong = a.prepare_save(SavePurpose::Save).unwrap();
    assert!(!b.finish_save(wrong, true));
    let ticket = a.prepare_save(SavePurpose::Save).unwrap();
    line(&mut a, [10., 0.], [15., 0.]);
    let mut reopened = CadRuntime::new();
    reopened.open_dxf(&ticket.bytes(), "drawing.dxf").unwrap();
    assert_eq!(reopened.drawing().unwrap().model.len(), 1);
    assert!(!a.finish_save(ticket, true));
    for (purpose, success) in [(SavePurpose::Export, true), (SavePurpose::Save, false)] {
        let ticket = a.prepare_save(purpose).unwrap();
        assert!(!a.finish_save(ticket, success));
    }
    assert!(a.is_dirty() && b.is_dirty());
    let ticket = a.prepare_save(SavePurpose::Save).unwrap();
    assert!(a.finish_save(ticket, true));
    assert!(!a.is_dirty() && b.is_dirty());
}

#[test]
fn block_edit_must_close_before_any_export() {
    for mode in ["bedit", "refedit"] {
        for commit in [true, false] {
            let mut r = CadRuntime::new();
            let h = line(&mut r, [0., 0.], [10., 0.]);
            r.execute("block", &json!({"name":"B","base":[0,0],"handles":[h]}))
                .unwrap();
            let independent = line(&mut r, [100., 0.], [110., 0.]);
            let edit = r.execute(mode, &json!({"name":"B"})).unwrap();
            let working = if mode == "bedit" {
                json!([r
                    .drawing()
                    .unwrap()
                    .model
                    .iter()
                    .next()
                    .unwrap()
                    .handle
                    .hex()])
            } else {
                edit.result["working"].clone()
            };
            r.execute("move", &json!({"handles":working,"delta":[10,20]}))
                .unwrap();
            assert!(r.export_dxf().is_err() && r.prepare_save(SavePurpose::Save).is_err());
            let (close, name) = r.block_edit().unwrap();
            assert_eq!(name, "B");
            let close = close.to_owned();
            r.execute(&close, &json!({"save":commit})).unwrap();
            let mut copy = CadRuntime::new();
            copy.open_dxf(&r.export_dxf().unwrap(), "copy.dxf").unwrap();
            let d = copy.drawing().unwrap();
            assert_eq!(d.model.len(), 2);
            assert!(
                d.model
                    .contains(doc::Handle::parse_hex(&independent).unwrap())
            );
            let p = d
                .block("B")
                .unwrap()
                .entities
                .iter()
                .next()
                .unwrap()
                .kind
                .grips()[0];
            assert_eq!(
                p,
                if commit {
                    Vec2::new(10., 20.)
                } else {
                    Vec2::ZERO
                }
            );
        }
    }
}

#[test]
fn paper_follows_history_and_dxf_ownership() {
    let mut r = CadRuntime::new();
    r.take_projection().unwrap();
    for input in ["LAYOUT", "Set", "Layout1"] {
        r.text(input).unwrap();
    }
    assert!(matches!(
        r.take_projection().unwrap(),
        Some(ProjectionUpdate::Replace(_))
    ));
    for input in ["LINE", "0,0", "10,0", ""] {
        r.text(input).unwrap();
    }
    let id = r.pick(Vec2::new(5., 0.), 0.1)[0];
    assert!(r.geometry().unwrap().entities.iter().any(|e| e.id() == id));
    assert_eq!(r.selectable_entities().len(), 1);
    assert!(r.execute("mspace", &json!({})).is_err());
    r.execute("layout.set", &json!({"name":"Model"})).unwrap();
    assert!(r.pick(Vec2::new(5., 0.), 0.1).is_empty());
    assert!(r.undo().unwrap());
    assert_eq!(r.edit_space(), doc::Space::Paper("Layout1".into()));
    assert!(r.selectable_entities().is_empty());
    assert!(r.redo().unwrap());
    let mut copy = CadRuntime::new();
    copy.open_dxf(&r.export_dxf().unwrap(), "copy.dxf").unwrap();
    copy.execute("layout.set", &json!({"name":"Layout1"}))
        .unwrap();
    assert_eq!(copy.pick(Vec2::new(5., 0.), 0.1), [id]);
}

#[test]
fn rotated_window_moves_only_inside_line() {
    let mut r = CadRuntime::new();
    let inside = line(&mut r, [45., 0.], [50., 0.]);
    let outside = line(&mut r, [0., 95.], [0., 100.]);
    r.set_viewport(800., 600., Vec2::ZERO, 600., std::f64::consts::FRAC_PI_4)
        .unwrap();
    let region = r
        .selection_region(Vec2::new(340., 200.), Vec2::new(460., 400.))
        .unwrap();
    let selected = r.select_region(&region);
    assert_eq!(selected.len(), 1);
    assert_eq!(handle(selected[0]).unwrap().hex(), inside);
    r.start("move").unwrap();
    r.window(region.corners[0], region.corners[2], false)
        .unwrap();
    for t in ["", "0,0", "10,0"] {
        r.text(t).unwrap();
    }
    let d = r.drawing().unwrap();
    for (h, x) in [(inside, 55.), (outside, 0.)] {
        assert_eq!(
            d.entity(doc::Handle::parse_hex(&h).unwrap())
                .unwrap()
                .kind
                .grips()[0]
                .x,
            x
        );
    }
    assert!(r.select_region(&region).is_empty());
}

#[test]
fn layer_bulk_is_atomic_and_undoable() {
    let mut r = CadRuntime::new();
    r.open_dxf(include_bytes!("../../test_colors.dxf"), "layers.dxf")
        .unwrap();
    let mut names: Vec<_> = r
        .drawing()
        .unwrap()
        .layers
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(names.len(), 7);
    r.take_projection().unwrap();
    names.push("invalid".into());
    assert!(r.edit_layers(0, &names, |l| l.locked = true).is_err());
    assert!(!r.can_undo());
    names.pop();
    names.push(names[0].clone());
    r.edit_layers(0, &names, |l| l.locked = true).unwrap();
    assert!(matches!(
        r.take_projection().unwrap(),
        Some(ProjectionUpdate::Layers(_))
    ));
    assert!(r.edit_layers(0, &names, |l| l.locked = false).is_err());
    r.edit_layers(1, &names, |l| l.locked = true).unwrap();
    assert_eq!(r.revision(), 1);
    r.undo().unwrap();
    assert!(!r.can_undo() && r.drawing().unwrap().layers.iter().all(|l| !l.locked));
    r.edit_layers(r.revision(), &names, |l| l.locked = false)
        .unwrap();
    assert!(r.redo().unwrap());
    assert!(r.drawing().unwrap().layers.iter().all(|l| l.locked));
}

#[test]
fn running_command_only_serializes_the_committed_document() {
    let mut r = CadRuntime::new();
    line(&mut r, [1., 2.], [3., 4.]);
    for input in ["LINE", "20,20", "30,30"] {
        r.text(input).unwrap();
    }
    assert!(r.is_active());
    let mut copy = CadRuntime::new();
    copy.open_dxf(&r.export_dxf().unwrap(), "copy.dxf").unwrap();
    assert_eq!(copy.drawing().unwrap().model.len(), 1);
    assert!(r.is_active());
}

#[test]
fn rotated_crossing_stretches_only_the_enclosed_endpoint() {
    let mut r = CadRuntime::new();
    line(&mut r, [45., 0.], [100., 0.]);
    r.set_viewport(800., 600., Vec2::ZERO, 600., std::f64::consts::FRAC_PI_4)
        .unwrap();
    let region = r
        .selection_region(Vec2::new(460., 400.), Vec2::new(340., 200.))
        .unwrap();
    assert!(region.crossing);
    assert_eq!(r.select_region(&region).len(), 1);
    r.start("stretch").unwrap();
    r.window(region.corners[0], region.corners[2], true)
        .unwrap();
    for t in ["", "0,0", "10,0"] {
        r.text(t).unwrap();
    }
    let e = r.drawing().unwrap().model.iter().next().unwrap();
    let doc::EntityKind::Line(l) = &e.kind else {
        panic!()
    };
    assert_eq!((l.a.x, l.b.x), (55., 100.));
}

#[test]
fn hatch_ellipse_uses_local_bearings_and_retains_exact_edges() {
    for (a, b, ccw) in [
        (0_f64, 45_f64, true),
        (330., 30., true),
        (330., 30., false),
        (0., 360., true),
        (0., 360., false),
    ] {
        let dxf = format!(
            "0\nSECTION\n2\nENTITIES\n0\nHATCH\n5\nAC\n2\nSOLID\n70\n1\n91\n1\n92\n16\n93\n1\n72\n3\n10\n0\n20\n0\n11\n0\n21\n10\n40\n0.5\n50\n{a}\n51\n{b}\n73\n{}\n97\n0\n75\n0\n0\nENDSEC\n0\nEOF\n",
            u8::from(ccw)
        );
        let mut r = CadRuntime::new();
        let mut src = dxf.into_bytes();
        for _ in 0..2 {
            r.open_dxf(&src, "ellipse.dxf").unwrap();
            let e = r.drawing().unwrap().model.iter().next().unwrap();
            let doc::EntityKind::Hatch(h) = &e.kind else {
                panic!()
            };
            let boundary = &h.loops[0];
            let edge = boundary.unmodified_edges().unwrap();
            let (_, _, ellipse, direction) = edge.ellipses[0];
            assert_eq!(ccw, direction);
            assert_eq!(ellipse.is_full(), b == 360.);
            let t = if ccw { ellipse.end } else { ellipse.start };
            let end = ellipse.at_param(t);
            let angle = if ccw { b.to_radians() } else { -b.to_radians() };
            assert!(end.near(
                Vec2::new(-angle.sin(), angle.cos())
                    * (10. / (angle.cos().powi(2) + 4. * angle.sin().powi(2)).sqrt()),
                1e-6
            ));
            assert!(boundary.tessellate(0.0001).len() > boundary.tessellate(0.1).len());
            src = r.export_dxf().unwrap();
        }
    }
}

#[test]
fn cyclic_insert_reports_truncation_and_does_not_duplicate_the_parent() {
    let dxf=b"0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nA\n0\nINSERT\n2\nA\n10\n0\n20\n0\n0\nLINE\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n2\nA\n10\n1\n20\n2\n0\nENDSEC\n0\nEOF\n";
    let mut job = hycad_runtime::DrawingImport::default();
    job.push(
        &hycad_runtime::TagStream::new(dxf, false)
            .unwrap()
            .next_chunk()
            .unwrap(),
    )
    .unwrap();
    while !job.map_batch().unwrap() {}
    while !job.project_batch().unwrap() {}
    assert_eq!(job.issues().len(), 1);
    let mut r = CadRuntime::new();
    let g = job.install(&mut r, "cycle.dxf").unwrap();
    assert_eq!(g.entities.len(), 1);
}

#[test]
fn local_recovery_keeps_only_committed_data_and_requires_a_real_save() {
    let mut original = CadRuntime::new();
    assert!(original.recovery_bytes().unwrap().is_none());
    line(&mut original, [0., 0.], [9., 0.]);
    original.start("line").unwrap();
    original.text("0,20").unwrap();
    original.text("5,20").unwrap();
    let bytes = original.recovery_bytes().unwrap().unwrap();
    assert!(original.is_dirty() && original.is_active());

    let mut copy = original.new_tab();
    copy.open_dxf(&bytes, "recovered.dxf").unwrap();
    copy.mark_recovered();
    assert_eq!(copy.drawing().unwrap().model.len(), 1);
    line(&mut copy, [0., 1.], [2., 1.]);
    copy.undo().unwrap();
    assert!(copy.is_dirty());
    let exported = copy.prepare_save(SavePurpose::Export).unwrap();
    assert!(!copy.finish_save(exported, true));
    let cancelled = copy.prepare_save(SavePurpose::Save).unwrap();
    assert!(!copy.finish_save(cancelled, false));
    assert!(copy.is_dirty());
    let saved = copy.prepare_save(SavePurpose::Save).unwrap();
    assert!(copy.finish_save(saved, true));
    assert!(!copy.is_dirty());
    assert!(copy.recovery_bytes().unwrap().is_none());
}

#[test]
fn viewport_clip_filters_picks_and_quick_select_without_changing_model_layers() {
    let mut r = CadRuntime::new();
    let id = line(&mut r, [0., 0.], [10., 0.]);
    line(&mut r, [1000., 0.], [1010., 0.]);
    r.execute("layout.set", &json!({"name":"Layout1"})).unwrap();
    let vp = r
        .execute("mview", &json!({"p1":[10,10],"p2":[60,60]}))
        .unwrap()
        .result["viewports"][0]
        .clone();
    r.execute(
        "viewport.set",
        &json!({"handle":vp,"center":[5,0],"scale":1}),
    )
    .unwrap();
    r.execute("mspace", &json!({"handle":vp})).unwrap();
    let Some(ProjectionUpdate::Replace(g)) = r.take_projection().unwrap() else {
        panic!("missing viewport")
    };
    let hit = r.pick(Vec2::new(5., 0.), 0.1)[0];
    assert!(g.entities.iter().any(|e| e.id() == hit));
    assert!(r.pick(Vec2::new(1005., 0.), 0.1).is_empty());
    assert_eq!(
        r.execute("qselect", &json!({"type":"Line"}))
            .unwrap()
            .result["handles"],
        json!([id])
    );
    r.execute("viewport.set", &json!({"handle":vp,"freeze":["0"]}))
        .unwrap();
    r.take_projection().unwrap();
    assert!(r.selection().is_empty());
    assert!(r.pick(Vec2::new(5., 0.), 0.1).is_empty());
    assert!(r.drawing().unwrap().layer("0").unwrap().visible());
    r.undo().unwrap();
    r.take_projection().unwrap();
    assert_eq!(r.pick(Vec2::new(5., 0.), 0.1), [hit]);
}

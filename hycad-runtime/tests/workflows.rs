use hycad_runtime::{CadRuntime, doc::EntityKind, geom::Vec2};
use serde_json::json;

fn line(runtime: &mut CadRuntime) -> String {
    runtime
        .execute("line", &json!({"points":[[5.,2.],[8.,6.]]}))
        .unwrap()
        .result["handles"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

fn add_text(r: &mut CadRuntime, value: &str) {
    r.execute("text", &json!({"at":[20,35], "height":2, "text":value}))
        .unwrap();
}

fn texts(r: &CadRuntime) -> Vec<&str> {
    r.drawing()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn clipboard_reaches_another_tab() {
    let mut a = CadRuntime::new();
    let h = line(&mut a);
    a.execute("copyclip", &json!({"handles":[h]})).unwrap();
    let mut b = a.new_tab();
    b.resume_tab(&mut a);
    b.execute("pasteorig", &json!({})).unwrap();
    assert_eq!(b.drawing().unwrap().model.len(), 1);
}

#[test]
fn find_respects_original_unicode_boundaries() {
    let mut r = CadRuntime::new();
    add_text(&mut r, "İ 中文 ABC 房间");
    r.execute("find", &json!({"find":"abc","replace":"门"}))
        .unwrap();
    assert_eq!(texts(&r), ["İ 中文 门 房间"]);
}

#[test]
fn ending_isolation_preserves_new_layers_and_edits() {
    let mut r = CadRuntime::new();
    r.execute("layer.new", &json!({"name":"Steel", "current":true}))
        .unwrap();
    let h = line(&mut r);
    r.execute("layer.current", &json!({"name":"0"})).unwrap();
    r.execute("layiso", &json!({"handles":[h]})).unwrap();
    r.execute("layer.new", &json!({"name":"Survey"})).unwrap();
    r.execute("layer.set", &json!({"name":"Steel","locked":true}))
        .unwrap();
    r.execute("layuniso", &json!({})).unwrap();
    assert!(r.drawing().unwrap().layer("Survey").is_some());
    assert!(r.drawing().unwrap().layer("Steel").unwrap().locked);
    assert_eq!(r.layer(), "0");
}

#[test]
fn polar_and_ortho_cannot_both_claim_the_cursor() {
    let mut r = CadRuntime::new();
    r.execute("ortho", &json!({"on":true})).unwrap();
    r.execute("polar", &json!({"on":true})).unwrap();
    assert_eq!(r.snap_settings()["ortho"], false);
    assert_eq!(r.snap_settings()["polar"], true);
    r.execute("setvar", &json!({"name":"ORTHOMODE","value":1}))
        .unwrap();
    assert_eq!(r.snap_settings()["polar"], false);
    r.execute("setvar", &json!({"name":"AUTOSNAP","value":24}))
        .unwrap();
    assert_eq!(r.snap_settings()["ortho"], false);
    assert_eq!(r.snap_settings()["tracking"], true);
}

#[test]
fn plot_from_model_does_not_require_a_layout() {
    let mut r = CadRuntime::new();
    line(&mut r);
    assert!(r.plot("A4", true).is_ok());
}

#[test]
fn clipboard_keeps_definition_dependencies_and_destination_overrides() {
    let mut source = CadRuntime::new();
    source
        .execute(
            "layer.new",
            &json!({"name":"Notes","current":true, "color":"Red"}),
        )
        .unwrap();
    let h = line(&mut source);
    source
        .execute(
            "block",
            &json!({"name":"Detail","base":[5,2],"handles":[h]}),
        )
        .unwrap();
    source.execute("selectall", &json!({})).unwrap();
    source.execute("copybase", &json!({"base":[5,2]})).unwrap();
    assert!(
        !source.clipboard_info()["canPasteOriginal"]
            .as_bool()
            .unwrap()
    );
    let count = source.clipboard_info()["count"].clone();
    assert_eq!(count, 1);
    let mut target = source.new_tab();
    target.resume_tab(&mut source);
    assert_eq!(source.clipboard_info()["count"], 0);
    assert_eq!(target.clipboard_info()["canPasteOriginal"], true);
    target
        .execute("layer.new", &json!({"name":"Notes","color":"Blue"}))
        .unwrap();
    let color = target.drawing().unwrap().layer("Notes").unwrap().color;
    target.execute("pasteclip", &json!({"at":[60,80]})).unwrap();
    let d = target.drawing().unwrap();
    let EntityKind::Insert(i) = &d.model.iter().next().unwrap().kind else {
        panic!("expected a block reference")
    };
    assert_eq!((i.insert.x, i.insert.y), (60., 80.));
    assert_eq!(d.block("Detail").unwrap().entities.len(), 1);
    assert_eq!(d.layer("Notes").unwrap().color, color);
    target.undo().unwrap();
    assert!(target.drawing().unwrap().block("Detail").is_none());
    assert!(target.drawing().unwrap().model.is_empty());
    assert_eq!(target.clipboard_info()["count"], count);
    target.redo().unwrap();
    let bytes = target.export_dxf().unwrap();
    let mut reopened = CadRuntime::new();
    reopened.open_dxf(&bytes, "target.dxf").unwrap();
    assert_eq!(
        reopened
            .drawing()
            .unwrap()
            .block("Detail")
            .unwrap()
            .entities
            .len(),
        1
    );
}

#[test]
fn suspended_paste_survives_same_clip_but_never_inserts_a_replacement() {
    let mut source = CadRuntime::new();
    let h = line(&mut source);
    source.execute("copyclip", &json!({"handles":[h]})).unwrap();
    let mut target = source.new_tab();
    target.resume_tab(&mut source);
    target.start("pasteclip").unwrap();
    source.resume_tab(&mut target);
    target.resume_tab(&mut source);
    assert_eq!(target.command(), Some("pasteclip"));
    source.resume_tab(&mut target);
    let before = source.clipboard_info()["serial"].clone();
    assert!(source.execute("copyclip", &json!({"handles":[]})).is_err());
    assert_eq!(source.clipboard_info()["serial"], before);
    source.execute("cutclip", &json!({"handles":[h]})).unwrap();
    target.resume_tab(&mut source);
    assert!(!target.is_active());
    assert!(target.drawing().unwrap().model.is_empty());
    target.execute("pasteorig", &json!({})).unwrap();
    source.resume_tab(&mut target);
    assert_eq!(source.drawing().unwrap().model.len(), 0);
    source.undo().unwrap();
    assert_eq!(source.drawing().unwrap().model.len(), 1);
    assert_eq!(target.drawing().unwrap().model.len(), 1);
}

#[test]
fn find_preview_and_replace_share_visibility_scope_word_and_lock_rules() {
    let mut r = CadRuntime::new();
    add_text(&mut r, "abc ABc_1 Abc 中文 😀");
    add_text(&mut r, "ABC");
    for (layer, visible) in [("Hidden", false), ("Locked", true)] {
        r.execute("layer.new", &json!({"name":layer,"current":true}))
            .unwrap();
        add_text(&mut r, "ABC");
        r.execute(
            "layer.set",
            &json!({"name":layer,"on":visible,"locked":true}),
        )
        .unwrap();
    }
    r.execute("layer.current", &json!({"name":"0"})).unwrap();
    r.execute("layout.set", &json!({"name":"Layout1"})).unwrap();
    add_text(&mut r, "ABC");
    r.execute("layout.set", &json!({"name":"Model"})).unwrap();
    let before = r.revision();
    let query = json!({"find":"abc","wholeWord":true,"preview":true,"offset":1,"limit":1});
    let p = r.execute("find", &query).unwrap().result;
    assert_eq!(
        (&p["total"], &p["objects"], &p["locked"]),
        (&json!(4), &json!(3), &json!(1))
    );
    assert_eq!(p["matches"].as_array().unwrap().len(), 1);
    let h = p["matches"][0]["handle"].clone();
    assert_eq!(r.revision(), before);
    assert!(r.selection().is_empty());
    r.execute("select", &json!({"handles":[h]})).unwrap();
    let sel = r
        .execute(
            "find",
            &json!({"find":"ABC","replace":"门","selectionOnly":true,"expectedRevision":before}),
        )
        .unwrap();
    assert_eq!(sel.result["changed"], 1);
    assert!(
        r.execute(
            "find",
            &json!({"find":"门","replace":"X","expectedRevision":before})
        )
        .is_err()
    );
    assert_eq!(texts(&r), ["abc ABc_1 Abc 中文 😀", "门", "ABC", "ABC"]);
    r.undo().unwrap();
    let no_edit = r
        .execute(
            "find",
            &json!({"find":"ABC","matchCase":true,"replace":"ABC"}),
        )
        .unwrap();
    assert_eq!(no_edit.result["changed"], 0);
    assert!(r.can_redo());
    let all = r
        .execute(
            "find",
            &json!({"find":"abc","wholeWord":true,"replace":"X","limit":1}),
        )
        .unwrap();
    assert_eq!(all.result["changed"], 3);
    assert_eq!(texts(&r), ["X ABc_1 X 中文 😀", "X", "ABC", "ABC"]);
    r.undo().unwrap();
    assert_eq!(texts(&r), ["abc ABc_1 Abc 中文 😀", "ABC", "ABC", "ABC"]);
    r.execute("layout.set", &json!({"name":"Layout1"})).unwrap();
    assert_eq!(r.execute("find", &query).unwrap().result["total"], 1);
}

#[test]
fn mtext_preserves_codes_measurements_and_nested_fields_through_dxf() {
    let mut r = CadRuntime::new();
    let input = r"{\FABC;ABC}\P%<ABC%<ABC>%>% <> \C1;abc \U+00AB";
    r.execute("mtext", &json!({"at":[5,5],"text":input}))
        .unwrap();
    let rep = r"x{y}\z";
    let result = r
        .execute(
            "find",
            &json!({"find":"abc","replace":rep,"types":["MText"]}),
        )
        .unwrap();
    assert_eq!(result.result["changed"], 2);
    let expected = r"{\FABC;x\{y\}\\z}\P%<ABC%<ABC>%>% <> \C1;x\{y\}\\z \U+00AB";
    let mtext = |r: &CadRuntime| match &r.drawing().unwrap().model.iter().next().unwrap().kind {
        EntityKind::MText(t) => t.contents.clone(),
        _ => panic!("expected MText"),
    };
    assert_eq!(mtext(&r), expected);
    let mut reopened = r.new_tab();
    reopened
        .open_dxf(&r.export_dxf().unwrap(), "rich.dxf")
        .unwrap();
    assert_eq!(mtext(&reopened), expected);
    r.undo().unwrap();
    assert_eq!(mtext(&r), input);
}

#[test]
fn layer_states_persist_and_follow_renames_without_reviving_deleted_layers() {
    let mut r = CadRuntime::new();
    r.execute("layer.new", &json!({"name":"A","frozen":true,"plot":false}))
        .unwrap();
    r.execute("layer.new", &json!({"name":"Remove"})).unwrap();
    r.execute("layerstate.save", &json!({"name":"出图"}))
        .unwrap();
    r.execute("layer.set",&json!({"name":"A","newName":"B","on":false,"frozen":false,"locked":true,"plot":true,"color":"Red"})).unwrap();
    r.execute("layer.delete", &json!({"name":"Remove"}))
        .unwrap();
    r.execute("layer.new", &json!({"name":"Remove","on":false}))
        .unwrap();
    r.execute("layerstate.rename", &json!({"from":"出图","to":"归档"}))
        .unwrap();
    let mut reopened = r.new_tab();
    reopened
        .open_dxf(&r.export_dxf().unwrap(), "layers.dxf")
        .unwrap();
    let color = reopened.drawing().unwrap().layer("B").unwrap().color;
    let outcome = reopened
        .execute(
            "layerstate.restore",
            &json!({"name":"归档","properties":["visibility","plot"]}),
        )
        .unwrap();
    assert_eq!(outcome.result["changed"], 1);
    let d = reopened.drawing().unwrap();
    let b = d.layer("B").unwrap();
    assert!(b.frozen && b.locked && b.on && !b.plot && b.color == color);
    assert!(!d.layer("Remove").unwrap().on);
    reopened.undo().unwrap();
    assert!(!reopened.drawing().unwrap().layer("B").unwrap().frozen);
}

#[test]
fn isolation_follows_renames_and_current_layer_invariants_are_atomic() {
    let mut r = CadRuntime::new();
    r.execute("layer.new", &json!({"name":"A","frozen":true}))
        .unwrap();
    let before = r.revision();
    for (cmd, params) in [
        (
            "layer.set",
            json!({"name":"A","newName":"B","current":true}),
        ),
        (
            "layer.new",
            json!({"name":"Bad","current":true,"frozen":true}),
        ),
        ("layer.set", json!({"name":"0","newName":"Bad"})),
        ("layiso", json!({"names":["A","Missing"]})),
    ] {
        assert!(r.execute(cmd, &params).is_err());
    }
    assert_eq!(r.revision(), before);
    assert!(r.drawing().unwrap().layer_isolation.is_none());
    r.execute("layiso", &json!({"names":["A"]})).unwrap();
    assert_eq!(r.layer(), "A");
    r.execute("layer.set", &json!({"name":"A","newName":"B"}))
        .unwrap();
    r.execute("layiso", &json!({"names":["0"]})).unwrap();
    r.execute("layuniso", &json!({})).unwrap();
    assert!(r.drawing().unwrap().layer("B").unwrap().frozen);
    assert_eq!(r.layer(), "0");
    r.execute(
        "layer.set",
        &json!({"name":"B","newName":"C","current":true,"frozen":false}),
    )
    .unwrap();
    assert_eq!(r.layer(), "C");
    r.undo().unwrap();
    assert_eq!(r.layer(), "0");
    assert!(r.drawing().unwrap().layer("B").unwrap().frozen);
}

#[test]
fn drafting_preferences_are_shared_but_grid_spacing_has_drawing_undo() {
    let mut r = CadRuntime::new();
    let old = r.snap_settings();
    for patch in [
        json!({"polar":true,"ortho":true}),
        json!({"tracking":true,"polarang":0}),
        json!({"osmode":1,"aperture":60}),
        json!({"snap":true,"snapunit":[12,0]}),
    ] {
        assert!(r.execute("dsettings", &patch).is_err());
        assert_eq!(r.snap_settings(), old);
        assert!(!r.is_dirty());
    }
    r.execute(
        "dsettings",
        &json!({"snap":true,"snapunit":[10,5],"osmode":1,"polar":false,"aperture":12}),
    )
    .unwrap();
    let new = r.snap_settings();
    assert_eq!(new["snapunit"], json!([10., 5.]));
    assert!(r.is_dirty());
    let mut other = r.new_tab();
    other.resume_tab(&mut r);
    assert_eq!(other.snap_settings()["osmode"], 1);
    assert_eq!(other.snap_settings()["snapunit"], old["snapunit"]);
    other.execute("otrack", &json!({"on":true})).unwrap();
    r.resume_tab(&mut other);
    assert_eq!(r.snap_settings()["tracking"], true);
    assert_eq!(r.snap_settings()["snapunit"], new["snapunit"]);
    assert!(r.undo().unwrap());
    assert_eq!(r.snap_settings()["snapunit"], old["snapunit"]);
    assert_eq!(r.snap_settings()["osmode"], 1);
    assert!(r.redo().unwrap());
    let mut reopened = CadRuntime::new();
    reopened
        .open_dxf(&r.export_dxf().unwrap(), "grid.dxf")
        .unwrap();
    assert_eq!(reopened.snap_settings()["snapunit"], new["snapunit"]);
}

#[test]
fn command_and_grip_targets_obey_shift_snap_and_tracking() {
    let mut r = CadRuntime::new();
    r.set_viewport(800., 600., Vec2::new(50., 0.), 60., 0.)
        .unwrap();
    r.execute("line", &json!({"points":[[0,0],[100,0]]}))
        .unwrap();
    r.execute(
        "dsettings",
        &json!({"osmode":1,"aperture":10,"tracking":true,"polar":false}),
    )
    .unwrap();
    r.start("line").unwrap();
    let endpoint = Vec2::new(100.4, -0.1);
    let first = r.drafting_cursor(endpoint, 3.0, false, None);
    assert_eq!(first["snap_type"], "Endpoint");
    assert!(first["waitMs"].as_u64().unwrap() > 0);
    let acquired = r.drafting_cursor(endpoint, 3.5, false, None);
    assert_eq!(acquired["acquired"], json!([{"x":100.,"y":0.}]));
    let track = r.drafting_cursor(Vec2::new(100.2, 20.), 3.6, false, None);
    assert!(track["track"]["paths"].is_array());
    assert!((track["x"].as_f64().unwrap() - 100.).abs() < 1e-9);
    r.reset_tracking();
    let near_mid = Vec2::new(50., 0.1);
    assert_eq!(r.drafting_cursor(near_mid, 4., false, None)["found"], false);
    r.execute("osnap", &json!({"modes":["mid"]})).unwrap();
    let mid = r.drafting_cursor(near_mid, 5., false, None);
    assert_eq!(mid["snap_type"], "Midpoint");
    r.point_at(near_mid, false, 5.1).unwrap();
    let raw = Vec2::new(62., 2.);
    let grip = Some(Vec2::new(50., 0.));
    assert_eq!(r.drafting_cursor(raw, 5.2, false, grip)["y"], 2.);
    assert_eq!(r.drafting_cursor(raw, 5.3, true, grip)["y"], 0.);
    assert_eq!(r.drafting_cursor(raw, 5.4, true, None)["y"], 0.);
    r.point_at(raw, true, 5.5).unwrap();
    r.text("").unwrap();
    let EntityKind::Line(l) = &r.drawing().unwrap().model.iter().last().unwrap().kind else {
        panic!()
    };
    assert_eq!((l.a.x, l.a.y, l.b.x, l.b.y), (50., 0., 62., 0.));
    r.execute(
        "dsettings",
        &json!({"snap":true,"snapunit":[10,5],"osmode":0}),
    )
    .unwrap();
    let grid = r.drafting_cursor(Vec2::new(66.1, 9.6), 6., false, grip);
    assert_eq!(grid["x"], 70.);
    assert_eq!(grid["y"], 10.);
}

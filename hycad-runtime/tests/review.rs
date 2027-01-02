use hycad_runtime::{
    CadRuntime,
    doc::{EntityKind, Handle},
};
use serde_json::{Value, json};

fn line(r: &mut CadRuntime, a: [f64; 2], b: [f64; 2]) -> String {
    r.execute("line", &json!({"points":[a,b]})).unwrap().result["handles"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

fn end(r: &CadRuntime, h: &str) -> [f64; 2] {
    let entity = r
        .drawing()
        .unwrap()
        .entity(Handle::parse_hex(h).unwrap())
        .unwrap();
    let EntityKind::Line(l) = &entity.kind else {
        panic!("expected line")
    };
    [l.b.x, l.b.y]
}

fn query(r: &mut CadRuntime, cmd: &str, p: Value) -> Value {
    let out = r.execute(cmd, &p).unwrap();
    assert!(out.success);
    out.result
}

#[test]
fn cleanup_previews_and_commits_one_reviewed_transaction() {
    let mut r = CadRuntime::new();
    let gap = line(&mut r, [0., 0.], [9.95, 0.]);
    let other = line(&mut r, [10., 0.], [20., 0.]);
    let short = line(&mut r, [0., 10.], [9.95, 10.]);
    let long = line(&mut r, [0., 20.], [10.05, 20.]);
    let edge = line(&mut r, [10., 5.], [10., 25.]);
    let slope = line(&mut r, [0., 30.], [10., 30.01]);
    let revision = r.revision();
    let preview = query(&mut r, "geometrycleanup", json!({}));
    let issues = preview["issues"].as_array().unwrap();
    assert_eq!(r.revision(), revision);
    assert_eq!(
        issues
            .iter()
            .map(|i| i["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["gap", "undershoot", "overshoot", "angle"]
    );
    assert_eq!(issues[0]["options"].as_array().unwrap().len(), 3);
    assert_eq!(issues[3]["options"].as_array().unwrap().len(), 2);
    let choices: Vec<_> = issues
        .iter()
        .zip([2, 0, 0, 1])
        .map(|(i, opt)| json!({"id":i["id"],"option":opt}))
        .collect();
    let fixes = json!({"expectedRevision":revision,"fixes":choices});
    assert_eq!(
        query(&mut r, "geometrycleanup", fixes.clone())["changed"],
        5
    );
    assert_eq!(end(&r, &gap), [9.975, 0.]);
    assert_eq!(end(&r, &other), [20., 0.]);
    assert_eq!(end(&r, &short), [10., 10.]);
    assert_eq!(end(&r, &long), [10., 20.]);
    assert_eq!(end(&r, &edge), [10., 25.]);
    assert_eq!(end(&r, &slope), [10., 30.]);
    assert!(r.execute("geometrycleanup", &fixes).is_err());
    assert_eq!(
        query(&mut r, "geometrycleanup", json!({}))["issues"],
        json!([])
    );
    let mut copy = r.new_tab();
    copy.open_dxf(&r.export_dxf().unwrap(), "review.dxf")
        .unwrap();
    assert_eq!(end(&copy, &short), [10., 10.]);
    assert_eq!(end(&copy, &gap), [9.975, 0.]);
    r.undo().unwrap();
    assert_eq!(end(&r, &gap), [9.95, 0.]);
    assert_eq!(end(&r, &long), [10.05, 20.]);
    assert_eq!(end(&r, &short), [9.95, 10.]);
    assert!(r.can_redo());
    query(&mut r, "geometrycleanup", json!({}));
    assert!(r.can_redo());
}

#[test]
fn cleanup_protects_joints_locked_layers_selection_and_conflicts() {
    let mut r = CadRuntime::new();
    let a = line(&mut r, [0., 0.], [9.95, 0.]);
    let b = line(&mut r, [10., 0.], [10., 10.]);
    line(&mut r, [10., 0.], [20., 0.]);
    let c = line(&mut r, [9.98, -2.], [9.98, 2.]);
    let single = query(&mut r, "geometrycleanup", json!({"kinds":["gap"]}));
    for issue in single["issues"].as_array().unwrap() {
        assert_eq!(issue["options"].as_array().unwrap().len(), 1);
        assert_eq!(issue["options"][0]["edits"][0]["handle"], a);
    }
    query(&mut r, "select", json!({"handles":[a,c]}));
    let selection = r.selection();
    let result = query(&mut r, "geometrycleanup", json!({"selectionOnly":true}));
    assert_eq!(r.selection(), selection);
    assert_eq!(result["issues"].as_array().unwrap().len(), 1);
    let fix = json!({"id":result["issues"][0]["id"],"option":0});
    let revision = r.revision();
    assert!(
        r.execute(
            "geometrycleanup",
            &json!({"expectedRevision":revision,"fixes":[fix,fix]})
        )
        .is_err()
    );
    assert_eq!(r.revision(), revision);
    assert_eq!(end(&r, &a), [9.95, 0.]);
    assert_eq!(end(&r, &b), [10., 10.]);
    query(&mut r, "layer.set", json!({"name":"0","locked":true}));
    assert_eq!(query(&mut r, "geometrycleanup", json!({}))["scanned"], 0);
    assert!(
        r.execute("geometrycleanup", &json!({"tolerance":-1}))
            .is_err()
    );
}

#[test]
fn cycling_ignores_locked_objects_rejects_stale_views_and_feeds_select_prompt() {
    use hycad_runtime::{entity_id, geom::Vec2};
    let mut r = CadRuntime::new();
    let low = line(&mut r, [0., 0.], [60., 0.]);
    let top = line(&mut r, [20., 0.], [80., 0.]);
    query(&mut r, "layer.new", json!({"name":"Held","current":true}));
    line(&mut r, [0., 0.], [100., 0.]);
    query(&mut r, "layer.set", json!({"name":"Held","locked":true}));
    query(&mut r, "layer.current", json!({"name":"0"}));
    r.set_viewport(800., 600., Vec2::new(40., 0.), 60., 0.51)
        .unwrap();
    let p = Vec2::new(400., 300.);
    assert!(!r.overlap_at(p));
    query(&mut r, "selectioncycling", json!({}));
    assert!(r.overlap_at(p));
    let old = r.revision();
    let (list, info) = r.pick_list(p).unwrap().unwrap();
    assert_eq!(info["choices"].as_array().unwrap().len(), 2);
    assert_eq!(info["choices"][0]["handle"], top);
    let id = entity_id(Handle::parse_hex(&low).unwrap());
    r.pan_pixels(10., 0., None).unwrap();
    assert!(r.choose_pick(list, id, false).is_err());
    assert!(r.selection().is_empty());
    r.pan_pixels(-10., 0., None).unwrap();
    r.start("move").unwrap();
    let (list, _) = r.pick_list(p).unwrap().unwrap();
    assert!(r.choose_pick(list, id, false).unwrap().unwrap().success);
    assert_eq!(old, r.revision());
    r.text("").unwrap();
    assert!(r.pick_list(p).unwrap().is_none());
    r.text("0,0").unwrap();
    r.text("0,5").unwrap();
    assert_eq!(end(&r, &low), [60., 5.]);
    assert_eq!(end(&r, &top), [80., 0.]);
}

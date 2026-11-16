use hycad_runtime::{
    CadRuntime, OutcomeKind, ProjectionUpdate,
    doc::{EntityKind, Handle},
    geom::Vec2,
};
use serde_json::json;

fn line(runtime: &mut CadRuntime, from: [f64; 2], to: [f64; 2]) -> String {
    runtime
        .execute("line", &json!({"points":[from,to]}))
        .unwrap()
        .result["handles"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn editing_keeps_geometry_identity_history_and_dxf() {
    let mut runtime = CadRuntime::new();
    let target = line(&mut runtime, [0., 0.], [10., 0.]);
    let left = line(&mut runtime, [3., -5.], [3., 5.]);
    let right = line(&mut runtime, [7., -5.], [7., 5.]);
    runtime.take_projection().unwrap();
    let result = runtime
        .execute(
            "trim",
            &json!({"handle":target,"edges":[left,right],"pick":[5.,0.]}),
        )
        .unwrap();
    assert!(matches!(result.kind, OutcomeKind::Committed));
    let pieces = result.result["handles"].as_array().unwrap();
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0], target);
    let ProjectionUpdate::Delta(delta) = runtime.take_projection().unwrap().unwrap() else {
        panic!("small edit rebuilt the whole projection")
    };
    assert_eq!(
        (delta.added.len(), delta.modified.len(), delta.removed.len()),
        (1, 1, 0)
    );
    assert!(runtime.undo().unwrap());
    assert_eq!(runtime.drawing().unwrap().model.len(), 3);
    assert!(runtime.redo().unwrap());
    assert_eq!(runtime.drawing().unwrap().model.len(), 4);

    let bytes = runtime.export_dxf().unwrap();
    let mut reopened = CadRuntime::new();
    reopened.open_dxf(&bytes, "edited.dxf").unwrap();
    assert_eq!(reopened.drawing().unwrap().model.len(), 4);
    assert!(
        reopened
            .drawing()
            .unwrap()
            .entity(Handle::parse_hex(&target).unwrap())
            .is_some()
    );

    let mut runtime = CadRuntime::new();
    let target = line(&mut runtime, [0., 0.], [5., 0.]);
    let boundary = line(&mut runtime, [10., -5.], [10., 5.]);
    runtime
        .execute(
            "extend",
            &json!({"handle":target,"edges":[boundary],"pick":[5.,0.]}),
        )
        .unwrap();
    let entity = runtime
        .drawing()
        .unwrap()
        .entity(Handle::parse_hex(&target).unwrap())
        .unwrap();
    let EntityKind::Line(line) = &entity.kind else {
        panic!()
    };
    assert_eq!(line.b.x, 10.);
    runtime
        .execute(
            "stretch",
            &json!({"window":[[9.,-1.],[11.,1.]],"delta":[5.,2.]}),
        )
        .unwrap();
    let entity = runtime
        .drawing()
        .unwrap()
        .entity(Handle::parse_hex(&target).unwrap())
        .unwrap();
    let EntityKind::Line(line) = &entity.kind else {
        panic!()
    };
    assert_eq!((line.a.xy(), line.b.xy()), (Vec2::ZERO, Vec2::new(15., 2.)));

    let mut runtime = CadRuntime::new();
    let arc = runtime
        .execute(
            "arc",
            &json!({"center":[0.,0.],"radius":5.,"start":0.,"end":180.}),
        )
        .unwrap()
        .result["handle"]
        .clone();
    runtime
        .execute(
            "stretch",
            &json!({"window":[[4.5,-0.5],[5.5,0.5]],"delta":[2.,0.]}),
        )
        .unwrap();
    let e = runtime
        .drawing()
        .unwrap()
        .model
        .iter()
        .find(|e| matches!(e.kind, EntityKind::Arc(_)))
        .unwrap();
    let EntityKind::Arc(a) = &e.kind else {
        panic!()
    };
    let geometry = hycad_runtime::geom::Arc::new(a.center.xy(), a.radius, a.start, a.end);
    let endpoints = [geometry.start_point(), geometry.end_point()];
    assert!(endpoints.iter().any(|p| p.near(Vec2::new(7., 0.), 1e-9)));
    assert!(endpoints.iter().any(|p| p.near(Vec2::new(-5., 0.), 1e-9)));
    let _ = arc;
}

#[test]
fn every_button_reaches_the_registry_and_rejected_input_preserves_redo() {
    let mut runtime = CadRuntime::new();
    let catalog = runtime.catalog();
    let catalog = catalog.as_array().unwrap();
    for button in include_str!("../../hycad-app-cloud/index.html").split("<button") {
        let Some(tag) = button.split('>').next() else {
            continue;
        };
        let Some((_, tail)) = tag.split_once("data-cmd=\"") else {
            continue;
        };
        let command = tail.split('"').next().unwrap().to_lowercase();
        if command == "esc" {
            continue;
        }
        assert!(
            catalog.iter().any(|spec| spec["id"] == command
                || spec["aliases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a == &command)),
            "unregistered button {command}"
        );
        runtime
            .start(&command)
            .unwrap_or_else(|e| panic!("button {command}: {e}"));
        runtime.cancel().unwrap();
    }
    let target = line(&mut runtime, [0., 0.], [10., 0.]);
    runtime.set_selection([hycad_runtime::entity_id(
        Handle::parse_hex(&target).unwrap(),
    )]);
    runtime
        .execute("move", &json!({"handle":target,"delta":[2.,3.]}))
        .unwrap();
    assert!(runtime.undo().unwrap());
    assert!(runtime.can_redo());
    assert_eq!(runtime.selection().len(), 1);
    runtime
        .execute("move", &json!({"handle":target,"delta":[0.,0.]}))
        .unwrap();
    assert!(runtime.can_redo());
    runtime.redo().unwrap();
    assert_eq!(runtime.selection().len(), 1);
    runtime.execute("erase", &json!({})).unwrap();
    assert_eq!(runtime.drawing().unwrap().model.len(), 0);
    runtime.undo().unwrap();
    assert_eq!(runtime.drawing().unwrap().model.len(), 1);
    assert!(
        runtime
            .execute(
                "scale",
                &json!({"handle":target,"base":[0.,0.],"factor":-1.})
            )
            .is_err()
    );
    assert!(runtime.can_redo());
    runtime.start("circle").unwrap();
    runtime.text("0,0").unwrap();
    assert!(!runtime.text("-1").unwrap().success);
    assert!(runtime.is_active());
    assert!(runtime.text("5").unwrap().success);
    runtime.start("circle").unwrap();
    runtime.text("3p").unwrap();
    runtime.text("0,0").unwrap();
    runtime.text("1,0").unwrap();
    assert!(!runtime.text("2,0").unwrap().success);
    assert!(runtime.text("1,1").unwrap().success);
    assert!(!runtime.is_active());
}

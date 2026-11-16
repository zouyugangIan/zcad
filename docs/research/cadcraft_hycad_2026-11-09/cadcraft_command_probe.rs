use cadcraft_engine::{
    Session,
    doc::{EntityKind, Handle},
};
use serde_json::json;
fn line(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> String {
    s.execute("line", &json!({"points":[a,b]})).unwrap()["handles"][0]
        .as_str()
        .unwrap()
        .into()
}
#[test]
fn same_numeric_command_cases() {
    let mut s = Session::new();
    let h = line(&mut s, [0., 0.], [10., 0.]);
    let c1 = line(&mut s, [3., -5.], [3., 5.]);
    let c2 = line(&mut s, [7., -5.], [7., 5.]);
    let r = s
        .execute("trim", &json!({"handle":h,"edges":[c1,c2],"pick":[5.,0.]}))
        .unwrap();
    assert_eq!(r["handles"].as_array().unwrap().len(), 2);
    let ends: Vec<_> = r["handles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let e = s
                .doc()
                .unwrap()
                .entity(Handle::parse_hex(v.as_str().unwrap()).unwrap())
                .unwrap();
            if let EntityKind::Line(l) = &e.kind {
                (l.a.x, l.b.x)
            } else {
                panic!()
            }
        })
        .collect();
    assert_eq!(ends, vec![(0., 3.), (7., 10.)]);
    println!("trim_middle={ends:?}");
    s.undo().unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 3);
    s.redo().unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 4);
    let mut s = Session::new();
    let h = line(&mut s, [0., 0.], [5., 0.]);
    let edge = line(&mut s, [10., -5.], [10., 5.]);
    s.execute("extend", &json!({"handle":h,"edges":[edge],"pick":[5.,0.]}))
        .unwrap();
    if let EntityKind::Line(l) = &s
        .doc()
        .unwrap()
        .entity(Handle::parse_hex(&h).unwrap())
        .unwrap()
        .kind
    {
        assert_eq!(l.b.x, 10.);
        println!("extend_end={}", l.b.x);
    } else {
        panic!("EXTEND changed the target to a non-line entity");
    }
    let mut s = Session::new();
    let h = line(&mut s, [0., 0.], [10., 0.]);
    s.execute(
        "stretch",
        &json!({"window":[[9.,-1.],[11.,1.]],"delta":[5.,0.]}),
    )
    .unwrap();
    if let EntityKind::Line(l) = &s
        .doc()
        .unwrap()
        .entity(Handle::parse_hex(&h).unwrap())
        .unwrap()
        .kind
    {
        assert_eq!((l.a.x, l.b.x), (0., 15.));
        println!("stretch_end={}", l.b.x);
    } else {
        panic!("STRETCH changed the target to a non-line entity");
    }
}
#[test]
fn arc_endpoint_stretch_observation() {
    let mut s = Session::new();
    s.execute("circle", &json!({"center":[0.,0.],"radius":5.}))
        .unwrap();
    let h = s.doc().unwrap().model.last().unwrap().handle.hex();
    let edge = line(&mut s, [-10., 0.], [10., 0.]);
    s.execute("trim", &json!({"handle":h,"edges":[edge],"pick":[0.,5.]}))
        .unwrap();
    let handle = Handle::parse_hex(&h).unwrap();
    let before = s.doc().unwrap().entity(handle).unwrap().kind.clone();
    assert!(matches!(before, EntityKind::Arc(_)));
    s.execute(
        "stretch",
        &json!({"window":[[4.5,-0.5],[5.5,0.5]],"delta":[2.,0.]}),
    )
    .unwrap();
    let after = &s.doc().unwrap().entity(handle).unwrap().kind;
    println!("arc_endpoint_stretch_changed={}", before != *after);
    assert_eq!(&before, after);
}

use hycad_dwg::convert;
use hycad_runtime::{CadRuntime, ProjectionUpdate, geom::Vec2, handle};

fn open(bytes: &[u8]) -> CadRuntime {
    let (data, _) = convert(bytes).unwrap();
    let mut r = CadRuntime::new();
    r.open_dxf(&data, "sample.dwg").unwrap();
    r
}

#[test]
fn nested_child_is_visible_and_picks_parent() {
    let r = open(include_bytes!(
        "../../docs/research/drawing_2026_12_21/fixtures/nested.dwg"
    ));
    let d = r.drawing().unwrap();
    let parent = d
        .model
        .iter()
        .find(|e| matches!(&e.kind,hycad_runtime::doc::EntityKind::Insert(i) if i.block=="PARENT"))
        .unwrap();
    assert_eq!(
        r.geometry()
            .unwrap()
            .entities
            .iter()
            .filter(|e| handle(e.id()) == Some(parent.handle))
            .count(),
        2
    );
    assert_eq!(
        r.pick(Vec2::new(0., 4.), 0.01),
        [hycad_runtime::entity_id(parent.handle)]
    );
}

#[test]
fn zoom_restores_dashes_from_bounded_preview() {
    let mut r = open(include_bytes!(
        "../../docs/research/drawing_2026_12_21/fixtures/pattern-800.dwg"
    ));
    r.set_viewport(1280., 612., Vec2::new(400., 400.), 900., 0.)
        .unwrap();
    let Some(ProjectionUpdate::Replace(mut g)) = r.take_projection().unwrap() else {
        panic!()
    };
    assert_eq!(g.entities.len(), 2);
    for x in [20., 40., 20.] {
        r.set_viewport(1280., 612., Vec2::new(x, 20.), 8., 0.)
            .unwrap();
        let Some(ProjectionUpdate::Delta(delta)) = r.take_projection().unwrap() else {
            panic!()
        };
        delta.apply_to(&mut g);
        assert!(g.entities.len() > 10 && g.entities.len() < 8192);
        assert_eq!(g.entities, r.geometry().unwrap().entities);
    }
}

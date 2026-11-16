use hycad_commands::*;
use std::collections::HashMap;
fn p(x: f64, y: f64) -> Point2D {
    Point2D::new(x, y)
}
fn line(id: u128, a: Point2D, b: Point2D) -> Entity {
    Entity::Line {
        id: EntityId::from_u128(id),
        start: a,
        end: b,
        style: LineStyle::default(),
        layer: "0".into(),
    }
}
fn show(name: &str, d: GeometryDelta) {
    println!(
        "{name}: added={} modified={} removed={}",
        d.added.len(),
        d.modified.len(),
        d.removed.len()
    );
    for (_, e) in d.modified {
        if let Entity::Line { start, end, .. } = e {
            println!("  line=({},{})->({},{})", start.x, start.y, end.x, end.y);
        }
    }
}
fn main() {
    let target = line(1, p(0., 0.), p(10., 0.));
    let c1 = line(2, p(3., -5.), p(3., 5.));
    let c2 = line(3, p(7., -5.), p(7., 5.));
    let entities = HashMap::from([
        (target.id(), target.clone()),
        (c1.id(), c1.clone()),
        (c2.id(), c2.clone()),
    ]);
    let trim = TrimCommand::new(vec![target.id()], vec![c1.id(), c2.id()], vec![p(5., 0.)])
        .with_original_entities(entities.clone());
    show("trim_middle_expected_two_pieces", trim.execute().unwrap());
    let short = line(4, p(0., 0.), p(5., 0.));
    let boundary = line(5, p(10., -5.), p(10., 5.));
    let ext = ExtendCommand::new(vec![short.id()], vec![boundary.id()], vec![p(5., 0.)])
        .with_original_entities(HashMap::from([
            (short.id(), short),
            (boundary.id(), boundary),
        ]));
    show("extend_to_x10_expected_end10", ext.execute().unwrap());
    let circle = Entity::Circle {
        id: EntityId::from_u128(6),
        center: p(0., 0.),
        radius: 5.,
        style: LineStyle::default(),
        layer: "0".into(),
    };
    let cut = line(7, p(-10., 0.), p(10., 0.));
    let ct = TrimCommand::new(vec![circle.id()], vec![cut.id()], vec![p(0., 5.)])
        .with_original_entities(HashMap::from([(circle.id(), circle), (cut.id(), cut)]));
    show("trim_circle_expected_arc", ct.execute().unwrap());
    let t2 = line(8, p(0., 2.), p(10., 2.));
    let mut both = entities.clone();
    both.insert(t2.id(), t2.clone());
    let mt = TrimCommand::new(vec![target.id(), t2.id()], vec![c1.id()], vec![p(9., 0.)])
        .with_original_entities(both);
    show("trim_two_targets_one_pick", mt.execute().unwrap());
    let st = StretchCommand::new(vec![target.id()], (p(9., -1.), p(11., 1.)), p(5., 0.))
        .with_original_entities(HashMap::from([(target.id(), target.clone())]));
    show(
        "stretch_line_endpoint_expected_end15",
        st.execute().unwrap(),
    );
    let mut manager = CommandManager::new();
    let invalid = manager.execute_command(Box::new(TrimCommand::new(vec![], vec![], vec![])));
    let good = MoveCommand::new(vec![target.id()], p(1., 0.))
        .with_original_entities(HashMap::from([(target.id(), target)]));
    let next = manager.execute_command(Box::new(good));
    println!(
        "invalid_then_valid: first={:?}; second={:?}",
        invalid.err(),
        next.err()
    );
}

use hycad_core_types::{Entity, GeometryData, GeometryDelta, Layer, LineStyle, Point2D};
use uuid::Uuid;

#[test]
fn rkyv_roundtrip_geometry_data() {
    let mut geometry = GeometryData::new();
    geometry
        .layers
        .insert("A".to_string(), Layer::new("A".to_string()));

    let line = Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(2.0, 3.0),
        style: LineStyle::default(),
        layer: "A".to_string(),
    };
    geometry.add_entity(line.clone());

    let bytes = geometry.to_rkyv_bytes().expect("serialize geometry");
    let decoded = GeometryData::from_rkyv_bytes(&bytes).expect("deserialize geometry");

    assert_eq!(decoded.entities.len(), 1);
    assert_eq!(decoded.entities[0], line);
    assert_eq!(decoded.layers.len(), geometry.layers.len());
    assert_eq!(decoded.bounds, geometry.bounds);
}

#[test]
fn rkyv_snapshot_roundtrip_geometry_data() {
    let mut geometry = GeometryData::new();
    geometry
        .layers
        .insert("A".to_string(), Layer::new("A".to_string()));

    let line = Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(2.0, 3.0),
        style: LineStyle::default(),
        layer: "A".to_string(),
    };
    geometry.add_entity(line.clone());

    let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
    let decoded = GeometryData::deserialize_snapshot(&bytes).expect("deserialize snapshot");

    assert_eq!(decoded.entities.len(), 1);
    assert_eq!(decoded.entities[0], line);
    assert_eq!(decoded.layers.len(), geometry.layers.len());
    assert_eq!(decoded.bounds, geometry.bounds);
}

#[test]
fn rkyv_snapshot_fallback_geometry_data() {
    let mut geometry = GeometryData::new();
    geometry
        .layers
        .insert("A".to_string(), Layer::new("A".to_string()));

    let line = Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(-2.0, 1.0),
        end: Point2D::new(2.0, -3.0),
        style: LineStyle::default(),
        layer: "A".to_string(),
    };
    geometry.add_entity(line.clone());

    let raw = geometry.to_rkyv_bytes().expect("serialize raw");
    let decoded = GeometryData::deserialize_snapshot(&raw).expect("deserialize fallback");

    assert_eq!(decoded.entities.len(), 1);
    assert_eq!(decoded.entities[0], line);
}

#[test]
fn rkyv_roundtrip_geometry_delta() {
    let mut delta = GeometryDelta::new();
    let line = Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(-1.0, 0.5),
        end: Point2D::new(1.0, 2.5),
        style: LineStyle::default(),
        layer: "0".to_string(),
    };
    let remove_id = Uuid::new_v4();
    delta.add_entity(line.clone());
    delta.remove_entity(remove_id);

    let bytes = delta.to_rkyv_bytes().expect("serialize delta");
    let decoded = GeometryDelta::from_rkyv_bytes(&bytes).expect("deserialize delta");

    assert_eq!(decoded.added.len(), 1);
    assert_eq!(decoded.added[0], line);
    assert_eq!(decoded.removed.len(), 1);
    assert_eq!(decoded.removed[0], remove_id);
    assert_eq!(decoded.modified.len(), 0);
}

#[test]
fn rkyv_snapshot_roundtrip_geometry_delta() {
    let mut delta = GeometryDelta::new();
    let line = Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(-1.0, 0.5),
        end: Point2D::new(1.0, 2.5),
        style: LineStyle::default(),
        layer: "0".to_string(),
    };
    let remove_id = Uuid::new_v4();
    delta.add_entity(line.clone());
    delta.remove_entity(remove_id);

    let bytes = delta.serialize_delta().expect("serialize delta");
    let decoded = GeometryDelta::deserialize_delta(&bytes).expect("deserialize delta");

    assert_eq!(decoded.added.len(), 1);
    assert_eq!(decoded.added[0], line);
    assert_eq!(decoded.removed.len(), 1);
    assert_eq!(decoded.removed[0], remove_id);
    assert_eq!(decoded.modified.len(), 0);
}

#[test]
fn rkyv_snapshot_fallback_geometry_delta() {
    let mut delta = GeometryDelta::new();
    let line = Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(1.5, -2.5),
        end: Point2D::new(4.0, 3.5),
        style: LineStyle::default(),
        layer: "0".to_string(),
    };
    delta.add_entity(line.clone());

    let raw = delta.to_rkyv_bytes().expect("serialize raw");
    let decoded = GeometryDelta::deserialize_delta(&raw).expect("deserialize fallback");

    assert_eq!(decoded.added.len(), 1);
    assert_eq!(decoded.added[0], line);
}

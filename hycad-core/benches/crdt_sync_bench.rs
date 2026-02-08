use criterion::{black_box, criterion_group, criterion_main, BatchSize, Criterion};
use hycad_core::crdt_sync::{CrdtSync, EntityChange};
use hycad_core_types::{Entity, LineStyle, Point2D};
use rkyv::Deserialize;
use uuid::Uuid;

const RKYV_SCRATCH_BYTES: usize = 256;

fn create_test_entity(id: Uuid) -> Entity {
    Entity::Line {
        id,
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(100.0, 100.0),
        layer: "0".to_string(),
        style: LineStyle::default(),
    }
}

fn bench_entity_serialize_json(c: &mut Criterion) {
    let entity = create_test_entity(Uuid::from_u128(1));
    c.bench_function("crdt/entity_serialize_json", |b| {
        b.iter(|| {
            let payload = serde_json::to_string(black_box(&entity)).unwrap();
            black_box(payload)
        })
    });
}

fn bench_entity_serialize_rkyv(c: &mut Criterion) {
    let entity = create_test_entity(Uuid::from_u128(1));
    c.bench_function("crdt/entity_serialize_rkyv", |b| {
        b.iter(|| {
            let payload = rkyv::to_bytes::<_, RKYV_SCRATCH_BYTES>(black_box(&entity)).unwrap();
            black_box(payload)
        })
    });
}

fn bench_entity_deserialize_json(c: &mut Criterion) {
    let entity = create_test_entity(Uuid::from_u128(1));
    let json = serde_json::to_string(&entity).unwrap();

    c.bench_function("crdt/entity_deserialize_json", |b| {
        b.iter(|| {
            let decoded = serde_json::from_str::<Entity>(black_box(&json)).unwrap();
            black_box(decoded)
        })
    });
}

fn bench_entity_deserialize_rkyv(c: &mut Criterion) {
    let entity = create_test_entity(Uuid::from_u128(1));
    let bytes = rkyv::to_bytes::<_, RKYV_SCRATCH_BYTES>(&entity).unwrap();

    c.bench_function("crdt/entity_deserialize_rkyv", |b| {
        b.iter(|| {
            let archived =
                rkyv::check_archived_root::<Entity>(black_box(bytes.as_slice())).unwrap();
            let decoded: Entity = archived.deserialize(&mut rkyv::Infallible).unwrap();
            black_box(decoded)
        })
    });
}

fn bench_apply_local_change_rkyv(c: &mut Criterion) {
    c.bench_function("crdt/apply_local_change_rkyv", |b| {
        b.iter_batched(
            || {
                let sync = CrdtSync::new();
                let id = Uuid::from_u128(42);
                let change = EntityChange::Add {
                    id,
                    entity: create_test_entity(id),
                };
                (sync, change)
            },
            |(mut sync, change)| {
                let update = sync.apply_local_change(black_box(&change)).unwrap();
                black_box(update.len())
            },
            BatchSize::SmallInput,
        )
    });
}

fn bench_sync_batch_1000(c: &mut Criterion) {
    c.bench_function("crdt/sync_batch_1000", |b| {
        b.iter_batched(
            || {
                let mut producer = CrdtSync::new();
                let mut updates = Vec::with_capacity(1000);
                for i in 0..1000u128 {
                    let id = Uuid::from_u128(i + 1);
                    let change = EntityChange::Add {
                        id,
                        entity: create_test_entity(id),
                    };
                    updates.push(producer.apply_local_change(&change).unwrap());
                }
                updates
            },
            |updates| {
                let mut consumer = CrdtSync::new();
                for update in updates {
                    consumer.apply_remote_update(&update).unwrap();
                }
                black_box(consumer.to_entities().len())
            },
            BatchSize::SmallInput,
        )
    });
}

criterion_group!(
    benches,
    bench_entity_serialize_json,
    bench_entity_serialize_rkyv,
    bench_entity_deserialize_json,
    bench_entity_deserialize_rkyv,
    bench_apply_local_change_rkyv,
    bench_sync_batch_1000
);
criterion_main!(benches);

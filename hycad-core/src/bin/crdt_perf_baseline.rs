use hycad_core::crdt_sync::{CrdtSync, EntityChange};
use hycad_core_types::{Entity, LineStyle, Point2D};
use rkyv::Deserialize;
use serde::Serialize;
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const RKYV_SCRATCH_BYTES: usize = 256;
const SERIALIZATION_OPS: usize = 20_000;
const CRDT_LOCAL_CHANGE_OPS: usize = 5_000;
const CRDT_BATCH_ENTITY_COUNT: usize = 1_000;

#[derive(Debug, Clone)]
struct CliArgs {
    iterations: usize,
    output: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
struct CrdtPerfReport {
    schema_version: u32,
    generated_unix_ms: u128,
    iterations: usize,
    constants: ReportConstants,
    summary: SummaryMetrics,
    samples: Vec<IterationMetrics>,
}

#[derive(Debug, Serialize)]
struct ReportConstants {
    serialization_ops: usize,
    crdt_local_change_ops: usize,
    crdt_batch_entity_count: usize,
}

#[derive(Debug, Serialize)]
struct SummaryMetrics {
    json_serialize_avg_ns: f64,
    rkyv_serialize_avg_ns: f64,
    json_deserialize_avg_ns: f64,
    rkyv_deserialize_avg_ns: f64,
    crdt_add_avg_ns: f64,
    crdt_modify_avg_ns: f64,
    crdt_batch_1000_avg_us: f64,
    serialize_speedup_x: f64,
    deserialize_speedup_x: f64,
}

#[derive(Debug, Serialize)]
struct IterationMetrics {
    iteration: usize,
    json_serialize_ns: f64,
    rkyv_serialize_ns: f64,
    json_deserialize_ns: f64,
    rkyv_deserialize_ns: f64,
    crdt_add_ns: f64,
    crdt_modify_ns: f64,
    crdt_batch_1000_us: f64,
}

fn create_test_entity(id: Uuid, salt: f64) -> Entity {
    Entity::Line {
        id,
        start: Point2D::new(salt, salt),
        end: Point2D::new(100.0 + salt, 100.0 + salt),
        layer: "0".to_string(),
        style: LineStyle::default(),
    }
}

fn average<F>(items: &[IterationMetrics], select: F) -> f64
where
    F: Fn(&IterationMetrics) -> f64,
{
    if items.is_empty() {
        return 0.0;
    }
    items.iter().map(select).sum::<f64>() / items.len() as f64
}

fn ns_per_op(elapsed: std::time::Duration, ops: usize) -> f64 {
    elapsed.as_nanos() as f64 / ops as f64
}

fn parse_args() -> Result<CliArgs, String> {
    let mut iterations: usize = 10;
    let mut output: Option<PathBuf> = None;

    let args: Vec<String> = env::args().skip(1).collect();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--iterations" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--iterations requires a value".to_string())?;
                iterations = value
                    .parse::<usize>()
                    .map_err(|_| "--iterations must be a positive integer".to_string())?;
                if iterations == 0 {
                    return Err("--iterations must be >= 1".to_string());
                }
                i += 2;
            }
            "--output" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--output requires a value".to_string())?;
                output = Some(PathBuf::from(value));
                i += 2;
            }
            "-h" | "--help" => {
                return Err("help".to_string());
            }
            unknown => {
                return Err(format!("Unknown option: {unknown}"));
            }
        }
    }

    Ok(CliArgs { iterations, output })
}

fn print_usage() {
    println!(
        "Usage: cargo run -p hycad-core --bin crdt_perf_baseline -- [--iterations N] [--output path]"
    );
}

fn default_output_path() -> PathBuf {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    PathBuf::from("artifacts")
        .join("crdt-perf")
        .join(format!("crdt-perf-{now}.json"))
}

fn measure_json_serialize(entity: &Entity) -> f64 {
    let start = Instant::now();
    for _ in 0..SERIALIZATION_OPS {
        let payload = serde_json::to_string(black_box(entity)).unwrap();
        black_box(payload);
    }
    ns_per_op(start.elapsed(), SERIALIZATION_OPS)
}

fn measure_rkyv_serialize(entity: &Entity) -> f64 {
    let start = Instant::now();
    for _ in 0..SERIALIZATION_OPS {
        let payload = rkyv::to_bytes::<_, RKYV_SCRATCH_BYTES>(black_box(entity)).unwrap();
        black_box(payload);
    }
    ns_per_op(start.elapsed(), SERIALIZATION_OPS)
}

fn measure_json_deserialize(json: &str) -> f64 {
    let start = Instant::now();
    for _ in 0..SERIALIZATION_OPS {
        let entity = serde_json::from_str::<Entity>(black_box(json)).unwrap();
        black_box(entity);
    }
    ns_per_op(start.elapsed(), SERIALIZATION_OPS)
}

fn measure_rkyv_deserialize(bytes: &[u8]) -> f64 {
    let start = Instant::now();
    for _ in 0..SERIALIZATION_OPS {
        let archived = rkyv::check_archived_root::<Entity>(black_box(bytes)).unwrap();
        let entity: Entity = archived.deserialize(&mut rkyv::Infallible).unwrap();
        black_box(entity);
    }
    ns_per_op(start.elapsed(), SERIALIZATION_OPS)
}

fn measure_crdt_add() -> f64 {
    let mut sync = CrdtSync::new();
    let start = Instant::now();
    for i in 0..CRDT_LOCAL_CHANGE_OPS as u128 {
        let id = Uuid::from_u128(i + 1);
        let change = EntityChange::Add {
            id,
            entity: create_test_entity(id, i as f64),
        };
        let update = sync.apply_local_change(&change).unwrap();
        black_box(update.len());
    }
    ns_per_op(start.elapsed(), CRDT_LOCAL_CHANGE_OPS)
}

fn measure_crdt_modify() -> f64 {
    let mut sync = CrdtSync::new();
    let id = Uuid::from_u128(1);
    sync.apply_local_change(&EntityChange::Add {
        id,
        entity: create_test_entity(id, 0.0),
    })
    .unwrap();

    let start = Instant::now();
    for i in 0..CRDT_LOCAL_CHANGE_OPS {
        let change = EntityChange::Modify {
            id,
            entity: create_test_entity(id, i as f64),
        };
        let update = sync.apply_local_change(&change).unwrap();
        black_box(update.len());
    }
    ns_per_op(start.elapsed(), CRDT_LOCAL_CHANGE_OPS)
}

fn measure_crdt_batch_1000() -> f64 {
    let start = Instant::now();

    let mut producer = CrdtSync::new();
    let mut updates = Vec::with_capacity(CRDT_BATCH_ENTITY_COUNT);
    for i in 0..CRDT_BATCH_ENTITY_COUNT as u128 {
        let id = Uuid::from_u128(i + 1);
        let change = EntityChange::Add {
            id,
            entity: create_test_entity(id, i as f64),
        };
        updates.push(producer.apply_local_change(&change).unwrap());
    }

    let mut consumer = CrdtSync::new();
    for update in updates {
        consumer.apply_remote_update(&update).unwrap();
    }
    black_box(consumer.to_entities().len());

    start.elapsed().as_secs_f64() * 1_000_000.0
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = match parse_args() {
        Ok(value) => value,
        Err(err) if err == "help" => {
            print_usage();
            return Ok(());
        }
        Err(err) => {
            eprintln!("[crdt-perf] {err}");
            print_usage();
            std::process::exit(2);
        }
    };

    let mut samples = Vec::with_capacity(args.iterations);
    for iteration in 1..=args.iterations {
        let entity = create_test_entity(Uuid::from_u128(iteration as u128), iteration as f64);
        let json = serde_json::to_string(&entity)?;
        let rkyv = rkyv::to_bytes::<_, RKYV_SCRATCH_BYTES>(&entity)?;

        samples.push(IterationMetrics {
            iteration,
            json_serialize_ns: measure_json_serialize(&entity),
            rkyv_serialize_ns: measure_rkyv_serialize(&entity),
            json_deserialize_ns: measure_json_deserialize(&json),
            rkyv_deserialize_ns: measure_rkyv_deserialize(rkyv.as_slice()),
            crdt_add_ns: measure_crdt_add(),
            crdt_modify_ns: measure_crdt_modify(),
            crdt_batch_1000_us: measure_crdt_batch_1000(),
        });
    }

    let summary = SummaryMetrics {
        json_serialize_avg_ns: average(&samples, |s| s.json_serialize_ns),
        rkyv_serialize_avg_ns: average(&samples, |s| s.rkyv_serialize_ns),
        json_deserialize_avg_ns: average(&samples, |s| s.json_deserialize_ns),
        rkyv_deserialize_avg_ns: average(&samples, |s| s.rkyv_deserialize_ns),
        crdt_add_avg_ns: average(&samples, |s| s.crdt_add_ns),
        crdt_modify_avg_ns: average(&samples, |s| s.crdt_modify_ns),
        crdt_batch_1000_avg_us: average(&samples, |s| s.crdt_batch_1000_us),
        serialize_speedup_x: {
            let json = average(&samples, |s| s.json_serialize_ns);
            let rkyv = average(&samples, |s| s.rkyv_serialize_ns);
            if rkyv > 0.0 {
                json / rkyv
            } else {
                0.0
            }
        },
        deserialize_speedup_x: {
            let json = average(&samples, |s| s.json_deserialize_ns);
            let rkyv = average(&samples, |s| s.rkyv_deserialize_ns);
            if rkyv > 0.0 {
                json / rkyv
            } else {
                0.0
            }
        },
    };

    let report = CrdtPerfReport {
        schema_version: 1,
        generated_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        iterations: args.iterations,
        constants: ReportConstants {
            serialization_ops: SERIALIZATION_OPS,
            crdt_local_change_ops: CRDT_LOCAL_CHANGE_OPS,
            crdt_batch_entity_count: CRDT_BATCH_ENTITY_COUNT,
        },
        summary,
        samples,
    };

    let output_path = args.output.unwrap_or_else(default_output_path);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&output_path, serde_json::to_vec_pretty(&report)?)?;

    println!("[crdt-perf] report: {}", output_path.display());
    println!(
        "[crdt-perf] serialize speedup={:.2}x, deserialize speedup={:.2}x, add={:.2}ns/op, modify={:.2}ns/op, batch1000={:.2}us",
        report.summary.serialize_speedup_x,
        report.summary.deserialize_speedup_x,
        report.summary.crdt_add_avg_ns,
        report.summary.crdt_modify_avg_ns,
        report.summary.crdt_batch_1000_avg_us
    );

    Ok(())
}

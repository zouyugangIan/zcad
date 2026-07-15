use hycad_core::{Entity, LineStyle, Point2D, TextLayoutCache, create_font_system};
use hycad_core_types::{TextScript, TextStyle};
use serde::Serialize;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug)]
struct Args {
    texts: usize,
    iterations: usize,
    output: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
struct ModeMetrics {
    mode: String,
    threshold: usize,
    total_ms: f64,
    avg_ms: f64,
    prepared_params: usize,
    hits: u64,
    misses: u64,
    rebuilds: u64,
    parallel_prepare_calls: u64,
    serial_prepare_calls: u64,
}

#[derive(Debug, Serialize)]
struct BenchmarkReport {
    schema_version: u32,
    generated_unix_ms: u128,
    text_entities: usize,
    iterations: usize,
    serial: ModeMetrics,
    parallel: ModeMetrics,
    speedup_ratio: f64,
}

fn parse_args() -> Result<Args, String> {
    let mut texts = 6000usize;
    let mut iterations = 4usize;
    let mut output = None;

    let args: Vec<String> = env::args().skip(1).collect();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--texts" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--texts requires a value".to_string())?;
                texts = value
                    .parse::<usize>()
                    .map_err(|_| "--texts must be a positive integer".to_string())?;
                if texts == 0 {
                    return Err("--texts must be >= 1".to_string());
                }
                i += 2;
            }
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
                    .ok_or_else(|| "--output requires a path".to_string())?;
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

    Ok(Args {
        texts,
        iterations,
        output,
    })
}

fn print_usage() {
    println!(
        "Usage: cargo run -p hycad-core --features rayon --bin text_prep_bench -- [--texts N] [--iterations N] [--output path]"
    );
}

fn build_entities(count: usize) -> Vec<Entity> {
    let mut entities = Vec::with_capacity(count);
    for i in 0..count {
        let (content, script_hint, font_family, fallback_chain) = match i % 3 {
            0 => (
                format!("PIPE-{:05}", i),
                TextScript::Latin,
                "Noto Sans".to_string(),
                vec!["Inter".to_string(), "Noto Sans Symbols 2".to_string()],
            ),
            1 => (
                format!("桥梁标注{}", i % 97),
                TextScript::Cjk,
                "Noto Sans SC".to_string(),
                vec![
                    "WenQuanYi Micro Hei".to_string(),
                    "Noto Sans CJK SC".to_string(),
                ],
            ),
            _ => (
                format!("Ø{} ±{}", i % 30, i % 7),
                TextScript::Symbol,
                "Noto Sans Symbols 2".to_string(),
                vec!["Noto Sans".to_string(), "Roboto Mono".to_string()],
            ),
        };

        let width_factor = 0.9 + ((i % 5) as f32) * 0.12;
        let tracking = ((i % 4) as f32) * 0.05;
        let style_name = if i % 11 == 0 { "DIM" } else { "ANNOT" };

        let text_style = TextStyle::new(font_family)
            .with_fallback_chain(fallback_chain)
            .with_script_hint(Some(script_hint))
            .with_width_factor(width_factor)
            .with_tracking(tracking)
            .with_style_name(Some(style_name.to_string()));

        entities.push(Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::new((i % 200) as f64 * 3.2, (i / 200) as f64 * 2.6),
            content,
            height: 2.0 + ((i % 4) as f64) * 0.5,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "TEXT".to_string(),
            text_style: Some(text_style),
        });
    }
    entities
}

fn run_mode(entities: &[Entity], iterations: usize, threshold: usize, mode: &str) -> ModeMetrics {
    // Benchmark the same deterministic/system hybrid catalog used by the
    // production renderer; otherwise CJK samples measure missing-font fallback
    // scans instead of text preparation.
    let mut font_system = create_font_system();

    let mut cache = TextLayoutCache::with_parallel_threshold(threshold);
    let mut total_ms = 0.0f64;
    let mut prepared_params = 0usize;

    for i in 0..iterations {
        let scale = 0.7 + (i as f32) * 0.2;
        let start = Instant::now();
        let params = cache.prepare_texts(&mut font_system, entities, scale, false);
        total_ms += start.elapsed().as_secs_f64() * 1000.0;
        prepared_params += params.iter().filter(|item| item.is_some()).count();
    }

    let stats = cache.stats();
    ModeMetrics {
        mode: mode.to_string(),
        threshold,
        total_ms,
        avg_ms: total_ms / iterations as f64,
        prepared_params,
        hits: stats.hits,
        misses: stats.misses,
        rebuilds: stats.rebuilds,
        parallel_prepare_calls: stats.parallel_prepare_calls,
        serial_prepare_calls: stats.serial_prepare_calls,
    }
}

fn default_output_path() -> PathBuf {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    PathBuf::from("artifacts")
        .join("text-regression")
        .join(format!("text-prep-bench-{now}.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = match parse_args() {
        Ok(value) => value,
        Err(err) if err == "help" => {
            print_usage();
            return Ok(());
        }
        Err(err) => {
            eprintln!("[text-bench] {err}");
            print_usage();
            std::process::exit(2);
        }
    };

    let entities = build_entities(args.texts);
    let serial = run_mode(&entities, args.iterations, usize::MAX, "serial");
    let parallel = run_mode(&entities, args.iterations, 1, "parallel");
    let speedup_ratio = if parallel.total_ms > 0.0 {
        serial.total_ms / parallel.total_ms
    } else {
        0.0
    };

    let report = BenchmarkReport {
        schema_version: 1,
        generated_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        text_entities: args.texts,
        iterations: args.iterations,
        serial,
        parallel,
        speedup_ratio,
    };

    let output_path = args.output.unwrap_or_else(default_output_path);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&output_path, serde_json::to_vec_pretty(&report)?)?;

    println!("[text-bench] report: {}", output_path.display());
    println!(
        "[text-bench] serial={:.2}ms, parallel={:.2}ms, speedup={:.2}x",
        report.serial.total_ms, report.parallel.total_ms, report.speedup_ratio
    );

    Ok(())
}

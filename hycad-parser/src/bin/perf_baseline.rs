use hycad_parser::{DxfParser, Entity, GeometryData};
use serde::Serialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
struct CliArgs {
    input: PathBuf,
    output: Option<PathBuf>,
    iterations: usize,
}

#[derive(Debug, Serialize)]
struct BaselineReport {
    schema_version: u32,
    generated_unix_ms: u128,
    input_file: String,
    input_bytes: usize,
    iterations: usize,
    summary: SummaryMetrics,
    samples: Vec<IterationMetrics>,
    memory: MemoryMetrics,
}

#[derive(Debug, Serialize)]
struct SummaryMetrics {
    parse_avg_ms: f64,
    snapshot_encode_avg_ms: f64,
    snapshot_decode_avg_ms: f64,
    first_frame_prep_avg_ms: f64,
    total_avg_ms: f64,
    snapshot_size_avg_bytes: f64,
    entity_count: usize,
    layer_count: usize,
    first_frame_workload: FirstFrameWorkload,
}

#[derive(Debug, Serialize)]
struct IterationMetrics {
    iteration: usize,
    parse_ms: f64,
    snapshot_encode_ms: f64,
    snapshot_decode_ms: f64,
    first_frame_prep_ms: f64,
    total_ms: f64,
    snapshot_bytes: usize,
}

#[derive(Debug, Serialize, Default, Clone)]
struct FirstFrameWorkload {
    lines: u64,
    circles_and_arcs: u64,
    polylines_and_splines: u64,
    texts: u64,
    others: u64,
    estimated_segments: u64,
    bounds_width: f64,
    bounds_height: f64,
}

#[derive(Debug, Serialize)]
struct MemoryMetrics {
    rss_before_mb: Option<f64>,
    rss_after_mb: Option<f64>,
    peak_rss_mb: Option<f64>,
}

fn print_usage() {
    println!(
        "Usage: cargo run -p hycad-parser --bin perf_baseline -- <input.dxf> [--iterations N] [--output path]"
    );
    println!("Example:");
    println!("  cargo run -p hycad-parser --bin perf_baseline -- test_view_fit.dxf --iterations 5");
}

fn parse_args_from(args: &[String]) -> Result<CliArgs, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Err("help".to_string());
    }

    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut iterations: usize = 3;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--output" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--output requires a value".to_string())?;
                output = Some(PathBuf::from(value));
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
            value if value.starts_with('-') => {
                return Err(format!("Unknown option: {value}"));
            }
            value => {
                if input.is_some() {
                    return Err(format!(
                        "Only one input file is supported, extra argument: {value}"
                    ));
                }
                input = Some(PathBuf::from(value));
                i += 1;
            }
        }
    }

    let input = input.ok_or_else(|| "Missing input file path".to_string())?;
    Ok(CliArgs {
        input,
        output,
        iterations,
    })
}

fn parse_args() -> Result<CliArgs, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    parse_args_from(&args)
}

fn duration_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn read_proc_metric_kb(key: &str) -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find(|line| line.starts_with(key))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u64>().ok())
}

fn kb_to_mb(value_kb: Option<u64>) -> Option<f64> {
    value_kb.map(|kb| (kb as f64) / 1024.0)
}

fn simulate_first_frame_workload(geometry: &GeometryData) -> FirstFrameWorkload {
    let mut workload = FirstFrameWorkload::default();

    for entity in &geometry.entities {
        match entity {
            Entity::Line { .. } => {
                workload.lines += 1;
                workload.estimated_segments += 1;
            }
            Entity::Circle { .. } | Entity::Arc { .. } | Entity::Ellipse { .. } => {
                workload.circles_and_arcs += 1;
                workload.estimated_segments += 1;
            }
            Entity::Polyline { points, .. } => {
                workload.polylines_and_splines += 1;
                workload.estimated_segments += points.len().saturating_sub(1) as u64;
            }
            Entity::Spline { control_points, .. } => {
                workload.polylines_and_splines += 1;
                workload.estimated_segments += control_points.len().saturating_sub(1) as u64;
            }
            Entity::Text { .. } => {
                workload.texts += 1;
            }
            _ => {
                workload.others += 1;
            }
        }
    }

    workload.bounds_width = geometry.bounds.width();
    workload.bounds_height = geometry.bounds.height();
    workload
}

fn average<F>(items: &[IterationMetrics], select: F) -> f64
where
    F: Fn(&IterationMetrics) -> f64,
{
    if items.is_empty() {
        return 0.0;
    }
    items.iter().map(select).sum::<f64>() / (items.len() as f64)
}

fn default_output_path(input: &Path) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("baseline");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    PathBuf::from("artifacts")
        .join("perf-baseline")
        .join(format!("{stem}-{now}.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = match parse_args() {
        Ok(value) => value,
        Err(err) if err == "help" => {
            print_usage();
            return Ok(());
        }
        Err(err) => {
            eprintln!("[baseline] {err}");
            print_usage();
            std::process::exit(2);
        }
    };

    if !args.input.exists() {
        return Err(format!("Input file not found: {}", args.input.display()).into());
    }

    let input_bytes = fs::read(&args.input)?;
    let parser = DxfParser::new();
    let rss_before_kb = read_proc_metric_kb("VmRSS:");
    let mut peak_rss_kb = read_proc_metric_kb("VmHWM:").or(rss_before_kb);

    let mut samples = Vec::with_capacity(args.iterations);
    let mut entity_count = 0usize;
    let mut layer_count = 0usize;
    let mut first_frame_workload = FirstFrameWorkload::default();

    for iteration in 1..=args.iterations {
        let parse_start = Instant::now();
        let geometry = parser.parse_bytes(&input_bytes)?;
        let parse_ms = duration_ms(parse_start.elapsed());

        let encode_start = Instant::now();
        let snapshot = geometry.serialize_snapshot()?;
        let snapshot_encode_ms = duration_ms(encode_start.elapsed());

        let decode_start = Instant::now();
        let decoded = GeometryData::deserialize_snapshot(&snapshot)?;
        let snapshot_decode_ms = duration_ms(decode_start.elapsed());

        let first_frame_start = Instant::now();
        let workload = simulate_first_frame_workload(&decoded);
        let first_frame_prep_ms = duration_ms(first_frame_start.elapsed());

        entity_count = decoded.entities.len();
        layer_count = decoded.layers.len();
        first_frame_workload = workload;

        let total_ms = parse_ms + snapshot_encode_ms + snapshot_decode_ms + first_frame_prep_ms;
        samples.push(IterationMetrics {
            iteration,
            parse_ms,
            snapshot_encode_ms,
            snapshot_decode_ms,
            first_frame_prep_ms,
            total_ms,
            snapshot_bytes: snapshot.len(),
        });

        if let Some(current_hwm) = read_proc_metric_kb("VmHWM:") {
            peak_rss_kb = Some(peak_rss_kb.unwrap_or(current_hwm).max(current_hwm));
        }
    }

    let rss_after_kb = read_proc_metric_kb("VmRSS:");
    let generated_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let summary = SummaryMetrics {
        parse_avg_ms: average(&samples, |item| item.parse_ms),
        snapshot_encode_avg_ms: average(&samples, |item| item.snapshot_encode_ms),
        snapshot_decode_avg_ms: average(&samples, |item| item.snapshot_decode_ms),
        first_frame_prep_avg_ms: average(&samples, |item| item.first_frame_prep_ms),
        total_avg_ms: average(&samples, |item| item.total_ms),
        snapshot_size_avg_bytes: average(&samples, |item| item.snapshot_bytes as f64),
        entity_count,
        layer_count,
        first_frame_workload,
    };

    let report = BaselineReport {
        schema_version: 1,
        generated_unix_ms,
        input_file: args.input.to_string_lossy().to_string(),
        input_bytes: input_bytes.len(),
        iterations: args.iterations,
        summary,
        samples,
        memory: MemoryMetrics {
            rss_before_mb: kb_to_mb(rss_before_kb),
            rss_after_mb: kb_to_mb(rss_after_kb),
            peak_rss_mb: kb_to_mb(peak_rss_kb),
        },
    };

    let output_path = args
        .output
        .clone()
        .unwrap_or_else(|| default_output_path(&args.input));

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(&output_path, serde_json::to_vec_pretty(&report)?)?;

    println!("[baseline] report: {}", output_path.display());
    println!(
        "[baseline] parse={:.2}ms, encode={:.2}ms, decode={:.2}ms, first_frame={:.2}ms, total={:.2}ms",
        report.summary.parse_avg_ms,
        report.summary.snapshot_encode_avg_ms,
        report.summary.snapshot_decode_avg_ms,
        report.summary.first_frame_prep_avg_ms,
        report.summary.total_avg_ms
    );
    println!(
        "[baseline] entities={}, layers={}, snapshot_avg={:.0} bytes, peak_rss={}",
        report.summary.entity_count,
        report.summary.layer_count,
        report.summary.snapshot_size_avg_bytes,
        report
            .memory
            .peak_rss_mb
            .map(|v| format!("{v:.2} MB"))
            .unwrap_or_else(|| "N/A".to_string())
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_accepts_required_input() {
        let args = vec!["sample.dxf".to_string()];
        let parsed = parse_args_from(&args).expect("parse args");
        assert_eq!(parsed.input, PathBuf::from("sample.dxf"));
        assert_eq!(parsed.iterations, 3);
        assert!(parsed.output.is_none());
    }

    #[test]
    fn parse_args_reads_optional_flags() {
        let args = vec![
            "sample.dxf".to_string(),
            "--iterations".to_string(),
            "5".to_string(),
            "--output".to_string(),
            "out/report.json".to_string(),
        ];
        let parsed = parse_args_from(&args).expect("parse args");
        assert_eq!(parsed.iterations, 5);
        assert_eq!(parsed.output, Some(PathBuf::from("out/report.json")));
    }

    #[test]
    fn parse_args_rejects_missing_input() {
        let args: Vec<String> = Vec::new();
        let err = parse_args_from(&args).expect_err("should fail");
        assert!(err.contains("Missing input file path"));
    }
}

use glyphon::FontSystem;
use hycad_core::TextLayoutCache;
use hycad_core_types::{
    Color, Entity, LineStyle, Point2D, TextAlignment, TextScript, TextStyle, VerticalAlignment,
};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct GlyphSampleSuite {
    samples: Vec<GlyphSampleInput>,
}

#[derive(Debug, Deserialize)]
struct GlyphSampleInput {
    label: String,
    scene: String,
    font_family: String,
    #[serde(default)]
    fallback_chain: Vec<String>,
    script_hint: Option<String>,
    text: String,
}

#[derive(Debug, Serialize)]
struct ProbeReport {
    schema_version: u32,
    generated_unix_ms: u128,
    sample_file: String,
    sample_count: usize,
    glyph_miss_count: u64,
    glyph_miss_rate: f64,
    glyph_resolve_miss_count: u64,
    glyph_resolve_miss_rate: f64,
    glyph_miss_samples: Vec<GlyphMissSampleOut>,
    suspect_inputs: Vec<SuspectInputOut>,
}

#[derive(Debug, Serialize)]
struct GlyphMissSampleOut {
    character: String,
    codepoint: String,
    font_family: String,
    fallback_chain: Vec<String>,
    script_hint: String,
}

#[derive(Debug, Serialize)]
struct SuspectInputOut {
    label: String,
    scene: String,
    text: String,
    font_family: String,
    fallback_chain: Vec<String>,
    script_hint: Option<String>,
}

fn parse_script_hint(raw: Option<&str>) -> Option<TextScript> {
    match raw.unwrap_or_default().trim().to_lowercase().as_str() {
        "latin" => Some(TextScript::Latin),
        "cjk" => Some(TextScript::Cjk),
        "symbol" => Some(TextScript::Symbol),
        _ => None,
    }
}

fn contains_miss_candidate(text: &str) -> bool {
    text.chars()
        .any(|ch| matches!(ch, '\u{FFFD}' | '\u{25A1}' | '\u{25AF}' | '\u{25FB}'))
}

fn build_text_style(sample: &GlyphSampleInput) -> TextStyle {
    TextStyle {
        font_family: sample.font_family.clone(),
        fallback_chain: sample.fallback_chain.clone(),
        font_weight: 400,
        italic: false,
        width_factor: 1.0,
        oblique_angle_deg: 0.0,
        tracking: 0.0,
        line_spacing_factor: 1.0,
        is_mtext: false,
        reference_width: None,
        reference_height: None,
        drawing_direction: Some(hycad_core_types::TextFlowDirection::LeftToRight),
        style_name: Some(sample.label.clone()),
        script_hint: parse_script_hint(sample.script_hint.as_deref()),
        is_shx: false,
        alignment: TextAlignment::Left,
        vertical_alignment: VerticalAlignment::Baseline,
        inline_runs: Vec::new(),
    }
}

fn make_text_entity(index: usize, sample: &GlyphSampleInput) -> Entity {
    Entity::Text {
        id: Uuid::from_u128(index as u128 + 1),
        position: Point2D::new((index as f64) * 5.0, 0.0),
        content: sample.text.clone(),
        height: 2.5,
        rotation: 0.0,
        style: LineStyle {
            color: Color::ByLayer,
            ..LineStyle::default()
        },
        layer: "0".to_string(),
        text_style: Some(build_text_style(sample)),
    }
}

fn parse_args() -> Result<(PathBuf, Option<PathBuf>), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Err(
            "Usage: cargo run -p hycad-core --bin glyph_miss_probe -- <samples.json> [--output report.json]"
                .to_string(),
        );
    }

    let mut input = None;
    let mut output = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--output" => {
                let path = args
                    .get(i + 1)
                    .ok_or_else(|| "--output requires path".to_string())?;
                output = Some(PathBuf::from(path));
                i += 2;
            }
            arg if arg.starts_with('-') => return Err(format!("Unknown option: {arg}")),
            path => {
                if input.is_some() {
                    return Err("Only one sample file is supported".to_string());
                }
                input = Some(PathBuf::from(path));
                i += 1;
            }
        }
    }

    let input = input.ok_or_else(|| "Missing sample file path".to_string())?;
    Ok((input, output))
}

fn default_output_path(input: &Path) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("glyph-miss-report");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    PathBuf::from("artifacts")
        .join("text-regression")
        .join(format!("{stem}-{now}.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (input_path, output_path) = parse_args().map_err(|msg| {
        eprintln!("{msg}");
        std::io::Error::new(std::io::ErrorKind::InvalidInput, msg)
    })?;

    let raw = fs::read_to_string(&input_path)?;
    let suite: GlyphSampleSuite = serde_json::from_str(&raw)?;

    let mut font_system = FontSystem::new();
    if font_system.db().faces().count() == 0 {
        font_system.db_mut().load_system_fonts();
    }

    let entities: Vec<Entity> = suite
        .samples
        .iter()
        .enumerate()
        .map(|(idx, sample)| make_text_entity(idx, sample))
        .collect();

    let mut cache = TextLayoutCache::new();
    let _ = cache.prepare_texts(&mut font_system, &entities, 1.0, false);
    let stats = cache.stats();

    let suspect_inputs: Vec<SuspectInputOut> = suite
        .samples
        .iter()
        .filter(|sample| contains_miss_candidate(&sample.text))
        .map(|sample| SuspectInputOut {
            label: sample.label.clone(),
            scene: sample.scene.clone(),
            text: sample.text.clone(),
            font_family: sample.font_family.clone(),
            fallback_chain: sample.fallback_chain.clone(),
            script_hint: sample.script_hint.clone(),
        })
        .collect();

    let glyph_miss_rate = if suite.samples.is_empty() {
        0.0
    } else {
        stats.glyph_miss_count as f64 / suite.samples.len() as f64
    };
    let glyph_resolve_miss_rate = if suite.samples.is_empty() {
        0.0
    } else {
        stats.glyph_resolve_miss_count as f64 / suite.samples.len() as f64
    };

    let report = ProbeReport {
        schema_version: 1,
        generated_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        sample_file: input_path.to_string_lossy().to_string(),
        sample_count: suite.samples.len(),
        glyph_miss_count: stats.glyph_miss_count,
        glyph_miss_rate,
        glyph_resolve_miss_count: stats.glyph_resolve_miss_count,
        glyph_resolve_miss_rate,
        glyph_miss_samples: stats
            .glyph_miss_samples
            .iter()
            .map(|sample| GlyphMissSampleOut {
                character: sample.character.clone(),
                codepoint: sample.codepoint.clone(),
                font_family: sample.font_family.clone(),
                fallback_chain: sample.fallback_chain.clone(),
                script_hint: sample.script_hint.clone(),
            })
            .collect(),
        suspect_inputs,
    };

    let output = output_path.unwrap_or_else(|| default_output_path(&input_path));
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&output, serde_json::to_vec_pretty(&report)?)?;

    println!("[glyph-miss] report: {}", output.display());
    println!(
        "[glyph-miss] samples={}, miss_count={}, miss_rate={:.4}, resolve_miss_count={}, resolve_miss_rate={:.4}",
        report.sample_count,
        report.glyph_miss_count,
        report.glyph_miss_rate,
        report.glyph_resolve_miss_count,
        report.glyph_resolve_miss_rate
    );

    Ok(())
}

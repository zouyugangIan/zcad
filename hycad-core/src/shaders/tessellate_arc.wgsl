// Arc tessellation compute shader
// Generates line segments from arc parameters

struct ArcParams {
    center: vec2<f32>,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    color: u32,
    width: f32,
    _padding: f32,
}

struct LineInstance {
    start: vec2<f32>,
    end: vec2<f32>,
    color: vec4<f32>,
    start_low: vec2<f32>,
    end_low: vec2<f32>,
    width: f32,
}

struct TessellationConfig {
    base_segments: u32,
    min_segments: u32,
    max_segments: u32,
    zoom_level: f32,
}

struct CountUniform {
    arc_count: u32,
    max_segments_per_arc: u32,
    _pad0: u32,
    _pad1: u32,
}

@group(0) @binding(0) var<storage, read> arcs: array<ArcParams>;
@group(0) @binding(1) var<storage, read_write> lines: array<LineInstance>;
@group(0) @binding(2) var<uniform> config: TessellationConfig;
@group(0) @binding(3) var<uniform> counts: CountUniform;

const PI: f32 = 3.14159265359;
const TWO_PI: f32 = 6.28318530718;

// Unpack RGBA8 color from u32
fn unpack_color(packed: u32) -> vec4<f32> {
    let r = f32(packed & 0xFFu) / 255.0;
    let g = f32((packed >> 8u) & 0xFFu) / 255.0;
    let b = f32((packed >> 16u) & 0xFFu) / 255.0;
    let a = f32((packed >> 24u) & 0xFFu) / 255.0;
    return vec4<f32>(r, g, b, a);
}

// Calculate adaptive segment count
fn calculate_segments(radius: f32, sweep: f32) -> u32 {
    let angle_factor = abs(sweep) / TWO_PI;
    let base = u32(f32(config.base_segments) * angle_factor);
    
    // Adjust for zoom and radius
    let zoom_factor = clamp(sqrt(config.zoom_level * radius), 0.5, 2.0);
    let adjusted = u32(f32(base) * zoom_factor);
    
    return clamp(adjusted, config.min_segments, config.max_segments);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let arc_idx = global_id.x;
    
    // Bounds check
    if (arc_idx >= counts.arc_count) {
        return;
    }

    let arc = arcs[arc_idx];
    let color = unpack_color(arc.color);
    
    // Calculate sweep angle (CCW direction)
    var sweep = arc.end_angle - arc.start_angle;
    if (sweep < 0.0) {
        sweep = sweep + TWO_PI;
    }
    
    // Calculate number of segments
    let num_segments = calculate_segments(arc.radius, sweep);
    let step = sweep / f32(num_segments);
    
    // Output base index for this arc
    let output_base = arc_idx * counts.max_segments_per_arc;
    
    // Generate line segments
    var prev_angle = arc.start_angle;
    var prev_point = arc.center + vec2<f32>(
        cos(prev_angle) * arc.radius,
        sin(prev_angle) * arc.radius
    );
    
    for (var i = 0u; i < num_segments; i = i + 1u) {
        let curr_angle = arc.start_angle + step * f32(i + 1u);
        let curr_point = arc.center + vec2<f32>(
            cos(curr_angle) * arc.radius,
            sin(curr_angle) * arc.radius
        );
        
        // Write line instance
        let output_idx = output_base + i;
        if (output_idx < arrayLength(&lines)) {
            lines[output_idx].start = prev_point;
            lines[output_idx].end = curr_point;
            lines[output_idx].color = color;
            lines[output_idx].width = arc.width;
            lines[output_idx].start_low = vec2<f32>(0.0);
            lines[output_idx].end_low = vec2<f32>(0.0);
        }
        
        prev_point = curr_point;
    }
    
    // Zero out remaining slots for this arc
    for (var i = num_segments; i < counts.max_segments_per_arc; i = i + 1u) {
        let output_idx = output_base + i;
        if (output_idx < arrayLength(&lines)) {
            lines[output_idx].start = vec2<f32>(0.0, 0.0);
            lines[output_idx].end = vec2<f32>(0.0, 0.0);
            lines[output_idx].color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            lines[output_idx].width = 0.0;
        }
    }
}

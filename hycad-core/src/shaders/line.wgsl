// Professional CAD-quality line rendering with improved pixel stability
// Techniques: MSAA + smart pixel alignment + conservative rasterization
struct ViewUniform {
    view_proj: mat4x4<f32>,
    viewport_size: vec2<f32>,
    _padding: vec2<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @location(0) position: vec2<f32>,
}

struct InstanceInput {
    @location(1) start: vec2<f32>,
    @location(2) end: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) width: f32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) line_width: f32,
}

// Improved pixel snapping - only snap when beneficial
fn smart_snap_to_pixel(screen_pos: vec2<f32>, line_dir: vec2<f32>) -> vec2<f32> {
    // For near-horizontal/vertical lines, snap to pixel grid
    // For diagonal lines, use sub-pixel positioning for smoothness
    let abs_dir = abs(line_dir);
    let is_axis_aligned = max(abs_dir.x, abs_dir.y) > 0.95;
    
    if (is_axis_aligned) {
        // Snap to pixel centers for axis-aligned lines
        return floor(screen_pos) + 0.5;
    } else {
        // Use sub-pixel positioning for diagonal lines (MSAA will handle it)
        return screen_pos;
    }
}

@vertex
fn vs_main(
    vertex: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Transform to clip space
    let clip_start = view.view_proj * vec4<f32>(instance.start, 0.0, 1.0);
    let clip_end = view.view_proj * vec4<f32>(instance.end, 0.0, 1.0);
    
    // Convert to screen space (pixels)
    var screen_start = (clip_start.xy / clip_start.w * 0.5 + 0.5) * view.viewport_size;
    var screen_end = (clip_end.xy / clip_end.w * 0.5 + 0.5) * view.viewport_size;
    
    // Calculate line direction BEFORE snapping
    let screen_line = screen_end - screen_start;
    let screen_length = length(screen_line);
    
    var dir: vec2<f32>;
    var perp: vec2<f32>;
    
    if (screen_length < 0.1) {
        // Very short line - render as small square
        dir = vec2<f32>(1.0, 0.0);
        perp = vec2<f32>(0.0, 1.0);
    } else {
        dir = screen_line / screen_length;
        perp = vec2<f32>(-dir.y, dir.x);
        
        // Apply smart snapping AFTER calculating direction
        screen_start = smart_snap_to_pixel(screen_start, dir);
        screen_end = smart_snap_to_pixel(screen_end, dir);
    }
    
    // Build quad in screen space
    let t = (vertex.position.x + 1.0) * 0.5;
    let screen_center = mix(screen_start, screen_end, t);
    
    // Line width: ensure minimum visibility
    // Add 0.5 pixel to compensate for anti-aliasing edge
    let effective_width = max(instance.width, 1.0) + 0.5;
    let half_width = effective_width * 0.5;
    
    // Perpendicular offset for width
    let perp_offset = perp * vertex.position.y * half_width;
    
    // Conservative rasterization: extend along line to prevent gaps
    // Extend by half the line width to ensure overlap between segments
    let extend = dir * vertex.position.x * half_width * 0.6;
    
    let screen_pos = screen_center + perp_offset + extend;
    
    // Convert back to NDC
    let ndc = (screen_pos / view.viewport_size) * 2.0 - 1.0;
    
    // Use average depth
    let avg_w = (clip_start.w + clip_end.w) * 0.5;
    
    out.clip_position = vec4<f32>(ndc * avg_w, 0.0, avg_w);
    out.color = instance.color;
    out.uv = vertex.position;
    out.line_width = effective_width;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Adaptive anti-aliasing based on line width
    let edge_dist = abs(in.uv.y);
    
    // For thin lines, use softer falloff
    // For thick lines, use sharper edges
    let falloff_start = select(0.85, 0.90, in.line_width > 2.0);
    let falloff_end = select(0.95, 1.0, in.line_width > 2.0);
    
    let alpha = 1.0 - smoothstep(falloff_start, falloff_end, edge_dist);
    
    // Ensure minimum alpha for visibility (especially for thin lines)
    let min_alpha = select(0.15, 0.0, in.line_width > 1.5);
    let final_alpha = max(alpha, min_alpha) * in.color.a;
    
    return vec4<f32>(in.color.rgb, final_alpha);
}

// Line vertex shader with instanced rendering
struct ViewUniform {
    view_proj: mat4x4<f32>,
    viewport_size: vec2<f32>,  // Width and height in pixels
    _padding: vec2<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @location(0) position: vec2<f32>,  // Quad vertex position (-1 to 1)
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
}

@vertex
fn vs_main(
    vertex: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Transform start and end points to clip space
    let clip_start = view.view_proj * vec4<f32>(instance.start, 0.0, 1.0);
    let clip_end = view.view_proj * vec4<f32>(instance.end, 0.0, 1.0);
    
    // Convert to NDC (normalized device coordinates)
    let ndc_start = clip_start.xy / clip_start.w;
    let ndc_end = clip_end.xy / clip_end.w;
    
    // Calculate line direction in screen space
    let screen_line = ndc_end - ndc_start;
    let screen_length = length(screen_line);
    let screen_dir = screen_line / screen_length;
    let screen_perp = vec2<f32>(-screen_dir.y, screen_dir.x);
    
    // Apply line width in screen space (pixels to NDC)
    // NDC is -1 to 1 (range of 2), so we need to convert pixels to NDC
    let pixel_to_ndc_x = 2.0 / view.viewport_size.x;
    let pixel_to_ndc_y = 2.0 / view.viewport_size.y;
    let half_width_ndc = instance.width * 0.5 * pixel_to_ndc_y;
    
    // Build quad in screen space
    let ndc_center = (ndc_start + ndc_end) * 0.5;
    let ndc_offset = vertex.position.x * screen_dir * screen_length * 0.5 + 
                     vertex.position.y * screen_perp * half_width_ndc;
    
    let final_ndc = ndc_center + ndc_offset;
    
    // Use average w for depth
    let avg_w = (clip_start.w + clip_end.w) * 0.5;
    out.clip_position = vec4<f32>(final_ndc * avg_w, 0.0, avg_w);
    out.color = instance.color;
    out.uv = vertex.position;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Anti-aliased line edges
    let edge_distance = abs(in.uv.y);
    let alpha = 1.0 - smoothstep(0.8, 1.0, edge_distance);
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}
// Line vertex shader with instanced rendering
struct ViewUniform {
    view_proj: mat4x4<f32>,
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
    
    // Calculate line direction and perpendicular
    let line_vec = instance.end - instance.start;
    let line_length = length(line_vec);
    let line_dir = line_vec / line_length;
    let line_perp = vec2<f32>(-line_dir.y, line_dir.x);
    
    // Transform quad vertex to line space
    let half_width = instance.width * 0.5;
    let local_pos = vertex.position.x * line_dir * line_length * 0.5 + 
                    vertex.position.y * line_perp * half_width;
    
    let world_pos = (instance.start + instance.end) * 0.5 + local_pos;
    
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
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
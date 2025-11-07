// Circle vertex shader with instanced rendering
struct ViewUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @location(0) position: vec2<f32>,  // Quad vertex position (-1 to 1)
}

struct InstanceInput {
    @location(1) center: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
    @location(4) width: f32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) radius: f32,
    @location(3) width: f32,
}

@vertex
fn vs_main(
    vertex: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Scale quad to circle size
    let world_pos = instance.center + vertex.position * (instance.radius + instance.width);
    
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    out.color = instance.color;
    out.uv = vertex.position;
    out.radius = instance.radius;
    out.width = instance.width;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let distance = length(in.uv) * (in.radius + in.width);
    
    // Circle outline rendering
    let inner_radius = in.radius - in.width * 0.5;
    let outer_radius = in.radius + in.width * 0.5;
    
    // Anti-aliased circle edge
    let edge_width = 1.0;
    let inner_alpha = smoothstep(inner_radius - edge_width, inner_radius, distance);
    let outer_alpha = 1.0 - smoothstep(outer_radius, outer_radius + edge_width, distance);
    let alpha = inner_alpha * outer_alpha;
    
    if (alpha <= 0.0) {
        discard;
    }
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}
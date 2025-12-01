// Fill shader for solid fills (hatches, arrows, etc.)
// Supports anti-aliased edges via edge distance field

struct ViewUniform {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) edge_dist: f32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) edge_dist: f32,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = view.view_proj * vec4<f32>(in.position, 0.0, 1.0);
    out.color = in.color;
    out.edge_dist = in.edge_dist;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Anti-aliasing based on edge distance
    // edge_dist: 0 = on edge, 1 = interior
    let aa_width = 0.7; // Anti-aliasing width in pixels (approximate)
    let alpha_factor = smoothstep(0.0, aa_width, in.edge_dist);
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha_factor);
}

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
    
    // ═══════════════════════════════════════════════════════════════════════════
    // CANONICAL TRANSFORM: view_proj = Projection * Translation * Rotation
    // (computed on CPU in renderer.rs ViewTransform::to_matrix)
    // ═══════════════════════════════════════════════════════════════════════════
    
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
    // Optimized circle fragment shader
    // Pre-compute distance once
    let uv_len = length(in.uv);
    let distance = uv_len * (in.radius + in.width);
    
    // Circle outline rendering with pre-computed values
    let half_width = in.width * 0.5;
    let inner_radius = in.radius - half_width;
    let outer_radius = in.radius + half_width;
    
    // Anti-aliased circle edge using optimized smoothstep
    let edge_width = 1.0;
    
    // Compute inner and outer alpha using fma for efficiency
    // smoothstep(a, b, x) where range = b - a
    let inner_range = edge_width;  // inner_radius - (inner_radius - edge_width) = edge_width
    let inner_t = saturate((distance - (inner_radius - edge_width)) / inner_range);
    let inner_alpha = inner_t * inner_t * fma(-2.0, inner_t, 3.0);
    
    let outer_range = edge_width;  // (outer_radius + edge_width) - outer_radius = edge_width
    let outer_t = saturate((distance - outer_radius) / outer_range);
    let outer_alpha = 1.0 - outer_t * outer_t * fma(-2.0, outer_t, 3.0);
    
    let alpha = inner_alpha * outer_alpha;
    
    // Use select() instead of if/discard for better GPU utilization
    // Only discard if alpha is very small to avoid branch divergence
    let final_alpha = select(alpha, 0.0, alpha <= 0.001);
    
    return vec4<f32>(in.color.rgb, in.color.a * final_alpha);
}
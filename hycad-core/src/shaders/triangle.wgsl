// Triangle instance shader for filled geometry (hatches, solid arrows)
// Each instance is a single triangle with uniform color

// ═══════════════════════════════════════════════════════════════════════════
// ViewUniform must match line.wgsl exactly for shared bind group
// ═══════════════════════════════════════════════════════════════════════════
struct ViewUniform {
    projection: mat4x4<f32>,
    rotation: mat4x4<f32>,
    translation: vec4<f32>,
    viewport_size: vec2<f32>,
    _padding: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @builtin(vertex_index) vertex_index: u32,
    // Instance data
    @location(1) v0: vec2<f32>,
    @location(2) v1: vec2<f32>,
    @location(3) v2: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) barycentric: vec3<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    
    // Select vertex based on index (0, 1, 2)
    var position: vec2<f32>;
    var bary: vec3<f32>;
    
    switch (in.vertex_index % 3u) {
        case 0u: {
            position = in.v0;
            bary = vec3<f32>(1.0, 0.0, 0.0);
        }
        case 1u: {
            position = in.v1;
            bary = vec3<f32>(0.0, 1.0, 0.0);
        }
        case 2u, default: {
            position = in.v2;
            bary = vec3<f32>(0.0, 0.0, 1.0);
        }
    }
    
    // ═══════════════════════════════════════════════════════════════════════════
    // CANONICAL TRANSFORM ORDER (must match line.wgsl, text_renderer_gpu.rs)
    // P_clip = Projection * Rotation * (P_world + Translation)
    // ═══════════════════════════════════════════════════════════════════════════
    
    // Step 1: Apply rotation, then view-space translation (pan)
    let pos_rotated = view.rotation * vec4<f32>(position, 0.0, 1.0);
    let pos_view = pos_rotated + vec4<f32>(view.translation.xy, 0.0, 0.0);
    
    // Step 3: Apply projection
    out.clip_position = view.projection * pos_view;
    out.color = in.color;
    out.barycentric = bary;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Calculate edge distance for anti-aliasing
    // Minimum barycentric coordinate indicates distance to nearest edge
    let min_bary = min(min(in.barycentric.x, in.barycentric.y), in.barycentric.z);
    
    // Anti-aliasing: smooth transition at edges
    // fwidth gives us the rate of change for proper AA width
    let edge_width = fwidth(min_bary) * 1.5;
    let alpha_factor = smoothstep(0.0, edge_width, min_bary);
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha_factor);
}

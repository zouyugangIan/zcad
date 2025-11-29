// Circle vertex shader with instanced rendering
// Uses same ViewUniform structure as line.wgsl for consistency
struct ViewUniform {
    projection: mat4x4<f32>,
    rotation: mat4x4<f32>,
    translation: vec4<f32>,
    viewport_size: vec2<f32>,
    _padding: vec2<f32>,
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
    // CANONICAL TRANSFORM ORDER (must match line.wgsl)
    // ═══════════════════════════════════════════════════════════════════════════
    // P_clip = Projection * Rotation * (P_world + Translation)
    // 
    // Step 1: P_translated = P_world + Translation  (pan)
    // Step 2: P_rotated = Rotation * P_translated   (view rotation)
    // Step 3: P_clip = Projection * P_rotated       (orthographic projection)
    // ═══════════════════════════════════════════════════════════════════════════
    
    // Scale quad to circle size
    let world_pos = instance.center + vertex.position * (instance.radius + instance.width);
    
    // Apply translation (pan)
    let translated = world_pos + view.translation.xy;
    
    // Apply rotation
    let rotated = view.rotation * vec4<f32>(translated, 0.0, 1.0);
    
    // Apply projection
    out.clip_position = view.projection * rotated;
    out.color = instance.color;
    out.uv = vertex.position;
    out.radius = instance.radius;
    out.width = instance.width;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // AutoCAD-style circle rendering with proper anti-aliasing
    // Works correctly for circles of any size
    
    // Calculate distance from center in world units
    let uv_len = length(in.uv);
    let total_extent = in.radius + in.width;
    let distance = uv_len * total_extent;
    
    // Circle outline rendering
    let half_width = max(in.width * 0.5, 0.5);  // Minimum half-width of 0.5 for visibility
    let inner_radius = in.radius - half_width;
    let outer_radius = in.radius + half_width;
    
    // Adaptive anti-aliasing edge width based on screen-space derivatives
    // This ensures smooth edges regardless of circle size
    // Use fwidth for screen-space derivative approximation
    let screen_derivative = fwidth(distance);
    let edge_width = max(screen_derivative * 1.5, 0.5);  // At least 0.5 world units
    
    // Compute inner edge alpha (fade in from inner_radius - edge_width to inner_radius)
    let inner_start = inner_radius - edge_width;
    let inner_alpha = smoothstep(inner_start, inner_radius, distance);
    
    // Compute outer edge alpha (fade out from outer_radius to outer_radius + edge_width)
    let outer_end = outer_radius + edge_width;
    let outer_alpha = 1.0 - smoothstep(outer_radius, outer_end, distance);
    
    // Combined alpha
    let alpha = inner_alpha * outer_alpha;
    
    // Discard fully transparent fragments
    if (alpha <= 0.001) {
        discard;
    }
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}
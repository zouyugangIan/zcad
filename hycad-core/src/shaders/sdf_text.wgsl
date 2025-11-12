// SDF-based text rendering shader
// Uses Signed Distance Field font atlas for resolution-independent text
// Provides perfect anti-aliasing at any zoom level

struct ViewUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

// SDF font atlas texture
@group(1) @binding(0)
var sdf_texture: texture_2d<f32>;

@group(1) @binding(1)
var sdf_sampler: sampler;

struct VertexInput {
    @location(0) position: vec2<f32>,  // Quad vertex position (0 to 1)
    @location(1) tex_coord: vec2<f32>, // Texture coordinates
}

struct InstanceInput {
    @location(2) glyph_pos: vec2<f32>,      // Position in world space
    @location(3) glyph_size: vec2<f32>,     // Size of glyph quad
    @location(4) atlas_pos: vec2<f32>,      // Position in atlas (normalized)
    @location(5) atlas_size: vec2<f32>,     // Size in atlas (normalized)
    @location(6) color: vec4<f32>,          // Text color
    @location(7) outline_color: vec4<f32>,  // Outline color (optional)
    @location(8) outline_width: f32,        // Outline width in SDF units
    @location(9) smoothness: f32,           // Anti-aliasing smoothness
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) outline_color: vec4<f32>,
    @location(3) outline_width: f32,
    @location(4) smoothness: f32,
}

@vertex
fn vs_main(
    vertex: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Calculate world position for this glyph
    let world_pos = instance.glyph_pos + vertex.position * instance.glyph_size;
    
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    
    // Calculate texture coordinates in atlas
    out.tex_coord = instance.atlas_pos + vertex.tex_coord * instance.atlas_size;
    
    out.color = instance.color;
    out.outline_color = instance.outline_color;
    out.outline_width = instance.outline_width;
    out.smoothness = instance.smoothness;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample SDF value from atlas
    let sdf_value = textureSample(sdf_texture, sdf_sampler, in.tex_coord).r;
    
    // SDF threshold for edge detection
    // SDF values: < 0.5 = outside, > 0.5 = inside
    let edge_threshold = 0.5;
    
    // Calculate distance from edge
    let distance = sdf_value - edge_threshold;
    
    // Anti-aliased alpha based on distance
    // Use smoothness parameter for adaptive anti-aliasing
    let alpha = smoothstep(-in.smoothness, in.smoothness, distance);
    
    // Handle outline rendering if outline width > 0
    var final_color = in.color;
    
    if (in.outline_width > 0.0) {
        // Calculate outline alpha
        let outline_distance = abs(distance) - in.outline_width;
        let outline_alpha = 1.0 - smoothstep(-in.smoothness, in.smoothness, outline_distance);
        
        // Blend between fill and outline
        if (distance < 0.0) {
            // Outside the glyph - show outline only
            final_color = vec4<f32>(in.outline_color.rgb, in.outline_color.a * outline_alpha);
        } else {
            // Inside the glyph - blend fill with outline
            let fill_alpha = alpha;
            let blend_factor = smoothstep(0.0, in.outline_width, distance);
            final_color = mix(in.outline_color, in.color, blend_factor);
            final_color.a = max(fill_alpha, outline_alpha);
        }
    } else {
        // No outline - just use fill color with alpha
        final_color = vec4<f32>(in.color.rgb, in.color.a * alpha);
    }
    
    // Discard fully transparent fragments
    if (final_color.a <= 0.0) {
        discard;
    }
    
    return final_color;
}

// Alternative fragment shader for multi-channel SDF (better quality)
// Uses RGB channels for improved edge quality
@fragment
fn fs_main_msdf(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample multi-channel SDF from atlas
    let msd = textureSample(sdf_texture, sdf_sampler, in.tex_coord).rgb;
    
    // Calculate median of three channels
    let median = max(min(msd.r, msd.g), min(max(msd.r, msd.g), msd.b));
    
    // Calculate distance from edge
    let distance = median - 0.5;
    
    // Screen-space derivative for adaptive anti-aliasing
    let screen_px_distance = distance * in.smoothness;
    
    // Anti-aliased alpha
    let alpha = clamp(screen_px_distance + 0.5, 0.0, 1.0);
    
    // Handle outline rendering
    var final_color = in.color;
    
    if (in.outline_width > 0.0) {
        let outline_distance = abs(distance) - in.outline_width;
        let outline_screen_px_distance = outline_distance * in.smoothness;
        let outline_alpha = clamp(outline_screen_px_distance + 0.5, 0.0, 1.0);
        
        if (distance < 0.0) {
            final_color = vec4<f32>(in.outline_color.rgb, in.outline_color.a * (1.0 - outline_alpha));
        } else {
            let blend_factor = smoothstep(0.0, in.outline_width, distance);
            final_color = mix(in.outline_color, in.color, blend_factor);
            final_color.a = max(alpha, 1.0 - outline_alpha);
        }
    } else {
        final_color = vec4<f32>(in.color.rgb, in.color.a * alpha);
    }
    
    if (final_color.a <= 0.0) {
        discard;
    }
    
    return final_color;
}

// Shader for drop shadow effect
@fragment
fn fs_main_shadow(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample SDF value
    let sdf_value = textureSample(sdf_texture, sdf_sampler, in.tex_coord).r;
    
    // Shadow parameters (could be passed as uniforms)
    let shadow_offset = vec2<f32>(2.0, -2.0);  // Shadow offset in pixels
    let shadow_softness = 4.0;                  // Shadow blur radius
    
    // Sample SDF at shadow offset
    let shadow_tex_coord = in.tex_coord + shadow_offset / vec2<f32>(textureDimensions(sdf_texture, 0));
    let shadow_sdf = textureSample(sdf_texture, sdf_sampler, shadow_tex_coord).r;
    
    // Calculate shadow alpha
    let shadow_distance = shadow_sdf - 0.5;
    let shadow_alpha = smoothstep(-shadow_softness * in.smoothness, 0.0, shadow_distance);
    
    // Calculate main text alpha
    let distance = sdf_value - 0.5;
    let text_alpha = smoothstep(-in.smoothness, in.smoothness, distance);
    
    // Blend shadow and text
    let shadow_color = vec4<f32>(0.0, 0.0, 0.0, 0.5);  // Semi-transparent black shadow
    var final_color: vec4<f32>;
    
    if (text_alpha > 0.0) {
        // Text is visible - show text over shadow
        final_color = mix(shadow_color * shadow_alpha, in.color, text_alpha);
    } else {
        // Only shadow is visible
        final_color = shadow_color * shadow_alpha;
    }
    
    if (final_color.a <= 0.0) {
        discard;
    }
    
    return final_color;
}

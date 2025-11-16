// Text rendering shader

struct ViewUniforms {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> view: ViewUniforms;

@group(1) @binding(0)
var atlas_texture: texture_2d<f32>;

@group(1) @binding(1)
var atlas_sampler: sampler;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv_min: vec2<f32>,
    @location(3) uv_max: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

// Vertex shader generates a quad for each glyph instance
@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32,
    instance: VertexInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Generate quad vertices (0,0), (1,0), (0,1), (1,1)
    var quad_pos: vec2<f32>;
    var uv: vec2<f32>;
    
    switch vertex_index {
        case 0u: {
            quad_pos = vec2<f32>(0.0, 0.0);
            uv = instance.uv_min;
        }
        case 1u: {
            quad_pos = vec2<f32>(1.0, 0.0);
            uv = vec2<f32>(instance.uv_max.x, instance.uv_min.y);
        }
        case 2u: {
            quad_pos = vec2<f32>(0.0, 1.0);
            uv = vec2<f32>(instance.uv_min.x, instance.uv_max.y);
        }
        default: {
            quad_pos = vec2<f32>(1.0, 1.0);
            uv = instance.uv_max;
        }
    }
    
    // Calculate world position
    let world_pos = instance.position + quad_pos * instance.size;
    
    // Transform to clip space
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    out.uv = uv;
    out.color = instance.color;
    
    return out;
}

// Fragment shader samples from texture atlas
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let alpha = textureSample(atlas_texture, atlas_sampler, in.uv).r;
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

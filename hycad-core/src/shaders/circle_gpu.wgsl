struct ViewUniform {
    projection: mat4x4<f32>,
    rotation: mat4x4<f32>,
    translation: vec4<f32>,
    viewport_size: vec2<f32>,
    _padding: vec2<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;
@group(1) @binding(0) var<storage, read> visibility: array<u32>;

struct VertexInput {
    @location(0) position: vec2<f32>,
}

struct InstanceInput {
    @location(1) center: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
    @location(4) width: f32,
    @builtin(instance_index) instance_index: u32,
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

    if (visibility[instance.instance_index] == 0u) {
        out.clip_position = vec4<f32>(2.0, 2.0, 0.0, 1.0);
        out.color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        out.uv = vertex.position;
        out.radius = 0.0;
        out.width = 0.0;
        return out;
    }

    let world_pos = instance.center + vertex.position * (instance.radius + instance.width);
    let rotated = view.rotation * vec4<f32>(world_pos, 0.0, 1.0);
    let view_pos = rotated + vec4<f32>(view.translation.xy, 0.0, 0.0);
    out.clip_position = view.projection * view_pos;
    out.color = instance.color;
    out.uv = vertex.position;
    out.radius = instance.radius;
    out.width = instance.width;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv_len = length(in.uv);
    let total_extent = in.radius + in.width;
    let distance = uv_len * total_extent;
    let half_width = max(in.width * 0.5, 0.5);
    let inner_radius = in.radius - half_width;
    let outer_radius = in.radius + half_width;
    let screen_derivative = fwidth(distance);
    let edge_width = max(screen_derivative * 1.5, 0.5);
    let inner_start = inner_radius - edge_width;
    let inner_alpha = smoothstep(inner_start, inner_radius, distance);
    let outer_end = outer_radius + edge_width;
    let outer_alpha = 1.0 - smoothstep(outer_radius, outer_end, distance);
    let alpha = inner_alpha * outer_alpha;
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

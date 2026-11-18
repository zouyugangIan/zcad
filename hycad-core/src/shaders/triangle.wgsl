struct TriangleInput {
    @builtin(vertex_index) vertex: u32,
    @location(1) v0: vec2<f32>,
    @location(2) v1: vec2<f32>,
    @location(3) v2: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) v0_low: vec2<f32>,
    @location(6) v1_low: vec2<f32>,
    @location(7) v2_low: vec2<f32>,
}

struct TriangleOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(in: TriangleInput) -> TriangleOutput {
    let high = array<vec2<f32>, 3>(in.v0, in.v1, in.v2);
    let low = array<vec2<f32>, 3>(in.v0_low, in.v1_low, in.v2_low);
    let pixel = view_pixels(high[in.vertex], low[in.vertex]);
    return TriangleOutput(clip_position(pixel), in.color);
}

@fragment
fn fs_main(in: TriangleOutput) -> @location(0) vec4<f32> {
    // Triangle coverage comes from rasterization. Fading individual triangle
    // edges here would expose the internal seams of a solid CAD fill.
    return in.color;
}

// WebGL2 software drivers may expand an indexed draw into one draw per
// instance. Fetch the same 64-byte LineInstance as four RGBA texels and
// submit the complete triangle list as one non-instanced draw.
@group(1) @binding(0) var line_data: texture_2d<f32>;

@vertex
fn vs_stream(@builtin(vertex_index) vertex: u32) -> LineOutput {
    let first = (vertex / 6u) * 4u;
    let width = textureDimensions(line_data).x;
    let p = vec2<i32>(i32(first % width), i32(first / width));
    let ends = textureLoad(line_data, p, 0);
    let color = textureLoad(line_data, p + vec2<i32>(1, 0), 0);
    let low = textureLoad(line_data, p + vec2<i32>(2, 0), 0);
    let weight = textureLoad(line_data, p + vec2<i32>(3, 0), 0).x;
    // Same winding and diagonal as QuadVertex::quad_indices().
    let i = vertex % 6u;
    let quad = vec2<f32>(
        select(-1.0, 1.0, i == 1u || i == 3u || i == 4u),
        select(-1.0, 1.0, i == 2u || i == 4u || i == 5u)
    );
    return project_line(LineInput(quad, ends.xy, ends.zw, color, weight, low.xy, low.zw));
}

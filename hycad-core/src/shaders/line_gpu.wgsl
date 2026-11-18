
@group(1) @binding(0) var<storage, read> visibility: array<u32>;

@vertex
fn vs_visible(in: LineInput, @builtin(instance_index) index: u32) -> LineOutput {
    if (visibility[index] == 0u) {
        return LineOutput(vec4<f32>(2.0, 2.0, 0.0, 1.0), vec4<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0);
    }
    return project_line(in);
}

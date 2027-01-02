// Vertex pulling through a stable, compacted list of original instance IDs.
// All four vec4s alias the existing 64-byte LineInstance vertex buffer.
@group(1) @binding(0) var<storage, read> visible: array<u32>;
@group(1) @binding(1) var<storage, read> lines: array<vec4<f32>>;
@vertex
fn vs_visible(@location(0) quad: vec2<f32>, @builtin(instance_index) i: u32) -> LineOutput {
    let first=visible[1u+i]*4u;
    let ends=lines[first];
    let low=lines[first+2u];
    return project_line(LineInput(quad,ends.xy,ends.zw,lines[first+1u],lines[first+3u].x,low.xy,low.zw));
}

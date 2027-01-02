// The 40-byte CircleInstance has a packed RGB(A) field at byte 12.
@group(1) @binding(0) var<storage, read> visible: array<u32>;
@group(1) @binding(1) var<storage, read> circles: array<f32>;
@vertex
fn vs_visible(@location(0) quad: vec2<f32>, @builtin(instance_index) i: u32) -> CircleOutput {
    let k=visible[1u+visible[0]+i]*10u;
    let center=vec2<f32>(circles[k],circles[k+1u]);
    let color=vec4<f32>(circles[k+3u],circles[k+4u],circles[k+5u],circles[k+6u]);
    let low=vec2<f32>(circles[k+8u],circles[k+9u]);
    return project_circle(CircleInput(quad,center,circles[k+2u],color,circles[k+7u],low));
}

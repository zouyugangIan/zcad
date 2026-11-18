// All primitive shaders use the same camera and backing-store coordinates.
struct ViewUniform {
    center: vec4<f32>,
    rotation_scale: vec4<f32>,
    viewport: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: ViewUniform;

fn view_pixels(high: vec2<f32>, low: vec2<f32>) -> vec2<f32> {
    let p = (high - view.center.xy) + (low - view.center.zw);
    let c = view.rotation_scale.x;
    let s = view.rotation_scale.y;
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y) * view.rotation_scale.z;
}

fn clip_position(pixel: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(pixel * view.viewport.zw, 0.0, 1.0);
}

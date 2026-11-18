struct CircleInput {
    @location(0) quad: vec2<f32>,
    @location(1) center: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
    @location(4) width: f32,
    @location(5) center_low: vec2<f32>,
}

struct CircleOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) radius: f32,
    @location(3) @interpolate(flat) half_width: f32,
}

fn project_circle(in: CircleInput) -> CircleOutput {
    let center = view_pixels(in.center, in.center_low);
    let radius = in.radius * view.rotation_scale.z;
    let half_width = max(0.5, in.width * 0.5);
    let offset = in.quad * (radius + half_width + 0.75);
    return CircleOutput(clip_position(center + offset), in.color, offset, radius, half_width);
}

@vertex
fn vs_main(in: CircleInput) -> CircleOutput {
    return project_circle(in);
}

@fragment
fn fs_main(in: CircleOutput) -> @location(0) vec4<f32> {
    let distance = abs(length(in.local) - in.radius);
    let coverage = clamp(in.half_width + 0.5 - distance, 0.0, 1.0);
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}

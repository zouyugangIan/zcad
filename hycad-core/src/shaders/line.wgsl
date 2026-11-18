struct LineInput {
    @location(0) quad: vec2<f32>,
    @location(1) start: vec2<f32>,
    @location(2) end: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) width: f32,
    @location(5) start_low: vec2<f32>,
    @location(6) end_low: vec2<f32>,
}

struct LineOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) segment_length: f32,
    @location(3) @interpolate(flat) half_width: f32,
}

fn project_line(in: LineInput) -> LineOutput {
    let a = view_pixels(in.start, in.start_low);
    let b = view_pixels(in.end, in.end_low);
    let segment = b - a;
    let segment_length = length(segment);
    let direction = select(vec2<f32>(1.0, 0.0), segment / max(segment_length, 1e-6), segment_length > 1e-6);
    let normal = vec2<f32>(-direction.y, direction.x);
    let half_width = max(0.5, in.width * 0.5);
    let padding = half_width + 0.75;
    let t = in.quad.x * 0.5 + 0.5;
    let extension = in.quad.x * padding;
    let across = in.quad.y * padding;
    let pixel = mix(a, b, t) + direction * extension + normal * across;
    return LineOutput(clip_position(pixel), in.color, vec2<f32>(t * segment_length + extension, across), segment_length, half_width);
}

@vertex
fn vs_main(in: LineInput) -> LineOutput {
    return project_line(in);
}

@fragment
fn fs_main(in: LineOutput) -> @location(0) vec4<f32> {
    let closest = clamp(in.local.x, 0.0, in.segment_length);
    let distance = length(vec2<f32>(in.local.x - closest, in.local.y));
    let coverage = clamp(in.half_width + 0.5 - distance, 0.0, 1.0);
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}

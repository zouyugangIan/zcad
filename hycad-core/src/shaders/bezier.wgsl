// Bézier curve shader with GPU-native parametric rendering
// Uses De Casteljau's algorithm for evaluation
// Supports quadratic and cubic Bézier curves

struct ViewUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @location(0) position: vec2<f32>,  // Quad vertex position (-1 to 1)
}

struct InstanceInput {
    @location(1) p0: vec2<f32>,  // Start point
    @location(2) p1: vec2<f32>,  // First control point
    @location(3) p2: vec2<f32>,  // Second control point (or end point for quadratic)
    @location(4) p3: vec2<f32>,  // End point (for cubic, unused for quadratic)
    @location(5) color: vec4<f32>,
    @location(6) width: f32,
    @location(7) curve_type: f32,  // 2.0 for quadratic, 3.0 for cubic
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local_pos: vec2<f32>,
    @location(2) p0: vec2<f32>,
    @location(3) p1: vec2<f32>,
    @location(4) p2: vec2<f32>,
    @location(5) p3: vec2<f32>,
    @location(6) width: f32,
    @location(7) curve_type: f32,
}

// De Casteljau's algorithm for quadratic Bézier
fn eval_quadratic_bezier(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, t: f32) -> vec2<f32> {
    let one_minus_t = 1.0 - t;
    let a = one_minus_t * p0 + t * p1;
    let b = one_minus_t * p1 + t * p2;
    return one_minus_t * a + t * b;
}

// De Casteljau's algorithm for cubic Bézier
fn eval_cubic_bezier(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, p3: vec2<f32>, t: f32) -> vec2<f32> {
    let one_minus_t = 1.0 - t;
    let a = one_minus_t * p0 + t * p1;
    let b = one_minus_t * p1 + t * p2;
    let c = one_minus_t * p2 + t * p3;
    let d = one_minus_t * a + t * b;
    let e = one_minus_t * b + t * c;
    return one_minus_t * d + t * e;
}

// Find closest point on Bézier curve to a given point (approximate)
fn distance_to_bezier(
    point: vec2<f32>,
    p0: vec2<f32>,
    p1: vec2<f32>,
    p2: vec2<f32>,
    p3: vec2<f32>,
    curve_type: f32
) -> f32 {
    var min_dist = 1000000.0;
    
    // Sample curve at multiple points to find closest
    let samples = 32;
    for (var i = 0; i <= samples; i = i + 1) {
        let t = f32(i) / f32(samples);
        var curve_point: vec2<f32>;
        
        if (curve_type < 2.5) {
            // Quadratic
            curve_point = eval_quadratic_bezier(p0, p1, p2, t);
        } else {
            // Cubic
            curve_point = eval_cubic_bezier(p0, p1, p2, p3, t);
        }
        
        let dist = length(point - curve_point);
        min_dist = min(min_dist, dist);
    }
    
    return min_dist;
}

@vertex
fn vs_main(
    vertex: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Calculate bounding box for the curve
    var min_x = min(min(instance.p0.x, instance.p1.x), min(instance.p2.x, instance.p3.x));
    var max_x = max(max(instance.p0.x, instance.p1.x), max(instance.p2.x, instance.p3.x));
    var min_y = min(min(instance.p0.y, instance.p1.y), min(instance.p2.y, instance.p3.y));
    var max_y = max(max(instance.p0.y, instance.p1.y), max(instance.p2.y, instance.p3.y));
    
    let center = vec2<f32>((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
    let size = vec2<f32>(max_x - min_x, max_y - min_y) * 0.5 + vec2<f32>(instance.width, instance.width);
    
    // Scale quad to bounding box
    let world_pos = center + vertex.position * size;
    
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    out.color = instance.color;
    out.local_pos = world_pos;
    out.p0 = instance.p0;
    out.p1 = instance.p1;
    out.p2 = instance.p2;
    out.p3 = instance.p3;
    out.width = instance.width;
    out.curve_type = instance.curve_type;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Calculate distance from fragment to Bézier curve
    let distance = distance_to_bezier(in.local_pos, in.p0, in.p1, in.p2, in.p3, in.curve_type);
    
    // Anti-aliased curve rendering
    let half_width = in.width * 0.5;
    let edge_width = 1.0;
    
    let alpha = 1.0 - smoothstep(half_width, half_width + edge_width, distance);
    
    if (alpha <= 0.0) {
        discard;
    }
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

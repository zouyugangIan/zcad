// B-spline shader with NURBS support
// Implements Non-Uniform Rational B-Splines for advanced curve rendering
// Supports variable control point counts and knot vectors

struct ViewUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

// Storage buffer for control points (variable count)
struct ControlPoints {
    points: array<vec2<f32>>,
}

@group(1) @binding(0)
var<storage, read> control_points: ControlPoints;

// Storage buffer for weights (for rational B-splines)
struct Weights {
    values: array<f32>,
}

@group(1) @binding(1)
var<storage, read> weights: Weights;

// Storage buffer for knot vector
struct KnotVector {
    knots: array<f32>,
}

@group(1) @binding(2)
var<storage, read> knot_vector: KnotVector;

struct VertexInput {
    @location(0) position: vec2<f32>,  // Quad vertex position (-1 to 1)
}

struct InstanceInput {
    @location(1) color: vec4<f32>,
    @location(2) width: f32,
    @location(3) degree: f32,           // B-spline degree (typically 2 or 3)
    @location(4) control_point_start: f32,  // Start index in control points buffer
    @location(5) control_point_count: f32,  // Number of control points
    @location(6) is_rational: f32,      // 1.0 for NURBS, 0.0 for non-rational
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local_pos: vec2<f32>,
    @location(2) width: f32,
    @location(3) degree: f32,
    @location(4) control_point_start: f32,
    @location(5) control_point_count: f32,
    @location(6) is_rational: f32,
}

// B-spline basis function (Cox-de Boor recursion formula)
fn basis_function(i: i32, p: i32, t: f32, knot_start: i32) -> f32 {
    // Base case: degree 0
    if (p == 0) {
        let k_i = knot_vector.knots[knot_start + i];
        let k_i1 = knot_vector.knots[knot_start + i + 1];
        if (t >= k_i && t < k_i1) {
            return 1.0;
        } else {
            return 0.0;
        }
    }
    
    // Recursive case
    let k_i = knot_vector.knots[knot_start + i];
    let k_ip = knot_vector.knots[knot_start + i + p];
    let k_i1 = knot_vector.knots[knot_start + i + 1];
    let k_ip1 = knot_vector.knots[knot_start + i + p + 1];
    
    var left = 0.0;
    var right = 0.0;
    
    let denom_left = k_ip - k_i;
    if (abs(denom_left) > 0.0001) {
        left = (t - k_i) / denom_left * basis_function(i, p - 1, t, knot_start);
    }
    
    let denom_right = k_ip1 - k_i1;
    if (abs(denom_right) > 0.0001) {
        right = (k_ip1 - t) / denom_right * basis_function(i + 1, p - 1, t, knot_start);
    }
    
    return left + right;
}

// Evaluate B-spline curve at parameter t
fn eval_bspline(t: f32, degree: i32, cp_start: i32, cp_count: i32, is_rational: bool) -> vec2<f32> {
    var point = vec2<f32>(0.0, 0.0);
    var weight_sum = 0.0;
    
    // Sum over all control points
    for (var i = 0; i < cp_count; i = i + 1) {
        let basis = basis_function(i, degree, t, 0);
        let cp = control_points.points[cp_start + i];
        
        if (is_rational) {
            let w = weights.values[cp_start + i];
            point = point + cp * basis * w;
            weight_sum = weight_sum + basis * w;
        } else {
            point = point + cp * basis;
            weight_sum = 1.0;
        }
    }
    
    if (weight_sum > 0.0001) {
        point = point / weight_sum;
    }
    
    return point;
}

// Find closest point on B-spline curve to a given point (approximate)
fn distance_to_bspline(
    point: vec2<f32>,
    degree: i32,
    cp_start: i32,
    cp_count: i32,
    is_rational: bool
) -> f32 {
    var min_dist = 1000000.0;
    
    // Sample curve at multiple points to find closest
    let samples = 64;  // Higher sample count for B-splines
    for (var i = 0; i <= samples; i = i + 1) {
        // Parameter range is typically [0, 1] for normalized B-splines
        let t = f32(i) / f32(samples);
        let curve_point = eval_bspline(t, degree, cp_start, cp_count, is_rational);
        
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
    
    // Calculate bounding box from control points
    let cp_start = i32(instance.control_point_start);
    let cp_count = i32(instance.control_point_count);
    
    var min_x = 1000000.0;
    var max_x = -1000000.0;
    var min_y = 1000000.0;
    var max_y = -1000000.0;
    
    for (var i = 0; i < cp_count; i = i + 1) {
        let cp = control_points.points[cp_start + i];
        min_x = min(min_x, cp.x);
        max_x = max(max_x, cp.x);
        min_y = min(min_y, cp.y);
        max_y = max(max_y, cp.y);
    }
    
    let center = vec2<f32>((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
    let size = vec2<f32>(max_x - min_x, max_y - min_y) * 0.5 + vec2<f32>(instance.width, instance.width);
    
    // Scale quad to bounding box
    let world_pos = center + vertex.position * size;
    
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    out.color = instance.color;
    out.local_pos = world_pos;
    out.width = instance.width;
    out.degree = instance.degree;
    out.control_point_start = instance.control_point_start;
    out.control_point_count = instance.control_point_count;
    out.is_rational = instance.is_rational;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let degree = i32(in.degree);
    let cp_start = i32(in.control_point_start);
    let cp_count = i32(in.control_point_count);
    let is_rational = in.is_rational > 0.5;
    
    // Calculate distance from fragment to B-spline curve
    let distance = distance_to_bspline(in.local_pos, degree, cp_start, cp_count, is_rational);
    
    // Anti-aliased curve rendering
    let half_width = in.width * 0.5;
    let edge_width = 1.0;
    
    let alpha = 1.0 - smoothstep(half_width, half_width + edge_width, distance);
    
    if (alpha <= 0.0) {
        discard;
    }
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

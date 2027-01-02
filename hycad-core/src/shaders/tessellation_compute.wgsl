// Compute shader for dynamic 2D tessellation
// Performs GPU-parallel tessellation of parametric curves
// Supports curvature-adaptive subdivision and view-dependent LOD

struct ViewParams {
    view_proj: mat4x4<f32>,
    viewport_size: vec2<f32>,
    zoom_level: f32,
    detail_factor: f32,
}

@group(0) @binding(0)
var<uniform> view_params: ViewParams;

// Input: Parametric curve definitions
struct CurveDefinition {
    curve_type: u32,        // 0=line, 1=circle, 2=arc, 3=ellipse, 4=bezier, 5=bspline
    control_points: array<vec2<f32>, 8>,  // Up to 8 control points
    parameters: vec4<f32>,  // Type-specific parameters (radius, angles, etc.)
    color: vec4<f32>,
    width: f32,
    lod_level: f32,         // Requested level of detail
    _padding: vec2<f32>,
}

@group(0) @binding(1)
var<storage, read> input_curves: array<CurveDefinition>;

// Output: Tessellated vertices
struct TessellatedVertex {
    position: vec2<f32>,
    color: vec4<f32>,
    width: f32,
    _padding: vec3<f32>,
}

@group(0) @binding(2)
var<storage, read_write> output_vertices: array<TessellatedVertex>;

// Output: Index buffer for triangles
@group(0) @binding(3)
var<storage, read_write> output_indices: array<u32>;

// Reset both words before dispatch. A nonzero overflow rejects this mesh.
struct Allocation { vertices: atomic<u32>, overflow: atomic<u32> }
@group(0) @binding(4)
var<storage, read_write> allocation: Allocation;

@group(0) @binding(5)
var<storage, read_write> index_counter: atomic<u32>;

// Constants
const PI: f32 = 3.14159265359;
const MAX_SEGMENTS: u32 = 256u;
const MIN_SEGMENTS: u32 = 4u;

// Calculate curvature for adaptive tessellation
fn calculate_curvature_circle(radius: f32) -> f32 {
    if (radius > 0.0001) {
        return 1.0 / radius;
    }
    return 0.0;
}

fn calculate_curvature_ellipse(major: f32, minor: f32, angle: f32) -> f32 {
    // Approximate curvature for ellipse at given angle
    let cos_a = cos(angle);
    let sin_a = sin(angle);
    let numerator = major * minor;
    let denominator = pow(major * major * sin_a * sin_a + minor * minor * cos_a * cos_a, 1.5);
    if (denominator > 0.0001) {
        return numerator / denominator;
    }
    return 0.0;
}

// Calculate required segment count based on curvature and view parameters
fn calculate_segment_count(curvature: f32, arc_length: f32) -> u32 {
    // Base segment count on curvature and zoom level
    let pixel_tolerance = 0.5;  // Maximum deviation in pixels
    let screen_space_curvature = curvature * view_params.zoom_level;
    
    // Calculate segments needed to maintain pixel tolerance
    var segments = u32(ceil(arc_length * screen_space_curvature / pixel_tolerance));
    
    // Apply detail factor
    segments = u32(f32(segments) * view_params.detail_factor);
    
    // Clamp to reasonable bounds
    return clamp(segments, MIN_SEGMENTS, MAX_SEGMENTS);
}

// Evaluate circle/arc at parameter t [0, 1]
fn eval_circle(center: vec2<f32>, radius: f32, start_angle: f32, end_angle: f32, t: f32) -> vec2<f32> {
    let angle = mix(start_angle, end_angle, t);
    return center + vec2<f32>(cos(angle), sin(angle)) * radius;
}

// Evaluate ellipse at parameter t [0, 1]
fn eval_ellipse(center: vec2<f32>, major_axis: vec2<f32>, minor_ratio: f32, start_angle: f32, end_angle: f32, t: f32) -> vec2<f32> {
    let angle = mix(start_angle, end_angle, t);
    let major_length = length(major_axis);
    let minor_length = major_length * minor_ratio;
    let rotation = atan2(major_axis.y, major_axis.x);
    
    // Ellipse in local space
    let local_x = cos(angle) * major_length;
    let local_y = sin(angle) * minor_length;
    
    // Rotate to world space
    let cos_rot = cos(rotation);
    let sin_rot = sin(rotation);
    let rotated = vec2<f32>(
        local_x * cos_rot - local_y * sin_rot,
        local_x * sin_rot + local_y * cos_rot
    );
    
    return center + rotated;
}

// Evaluate quadratic Bézier at parameter t [0, 1]
fn eval_bezier_quadratic(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, t: f32) -> vec2<f32> {
    let one_minus_t = 1.0 - t;
    return one_minus_t * one_minus_t * p0 + 2.0 * one_minus_t * t * p1 + t * t * p2;
}

// Evaluate cubic Bézier at parameter t [0, 1]
fn eval_bezier_cubic(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, p3: vec2<f32>, t: f32) -> vec2<f32> {
    let one_minus_t = 1.0 - t;
    let a = one_minus_t * p0 + t * p1;
    let b = one_minus_t * p1 + t * p2;
    let c = one_minus_t * p2 + t * p3;
    let d = one_minus_t * a + t * b;
    let e = one_minus_t * b + t * c;
    return one_minus_t * d + t * e;
}

// Two vertices per point, at most six indices per pair. Reserving
// against both limits in one CAS prevents holes after a failed strip.
fn allocate_vertices(count: u32) -> u32 {
    let capacity = min(arrayLength(&output_vertices), (arrayLength(&output_indices) / 6u) * 2u);
    var pos = atomicLoad(&allocation.vertices);
    loop {
        if (pos > capacity || count > capacity - pos) {
            atomicStore(&allocation.overflow, 1u);
            return 0xffffffffu;
        }
        let result = atomicCompareExchangeWeak(&allocation.vertices, pos, pos + count);
        if (result.exchanged) { break; }
        pos = result.old_value;
    }
    return pos;
}

// Generate line strip with width (as triangle strip)
fn generate_line_strip(vertices: array<vec2<f32>, MAX_SEGMENTS>, count: u32, color: vec4<f32>, width: f32) {
    if (count < 2u) {
        return;
    }
    
    let vertex_start = allocate_vertices(count * 2u);
    if (vertex_start == 0xffffffffu) { return; }
    let index_start = atomicAdd(&index_counter, (count - 1u) * 6u);
    
    let half_width = width * 0.5;
    
    // Generate vertices along the line with perpendicular offset
    for (var i = 0u; i < count; i = i + 1u) {
        let pos = vertices[i];
        
        // Calculate perpendicular direction
        var tangent: vec2<f32>;
        if (i == 0u) {
            tangent = normalize(vertices[1] - vertices[0]);
        } else if (i == count - 1u) {
            tangent = normalize(vertices[count - 1u] - vertices[count - 2u]);
        } else {
            tangent = normalize(vertices[i + 1u] - vertices[i - 1u]);
        }
        
        let normal = vec2<f32>(-tangent.y, tangent.x);
        
        // Create two vertices (top and bottom of line)
        output_vertices[vertex_start + i * 2u] = TessellatedVertex(
            pos + normal * half_width,
            color,
            width,
            vec3<f32>(0.0)
        );
        
        output_vertices[vertex_start + i * 2u + 1u] = TessellatedVertex(
            pos - normal * half_width,
            color,
            width,
            vec3<f32>(0.0)
        );
    }
    
    // Generate triangle strip indices
    for (var i = 0u; i < count - 1u; i = i + 1u) {
        let base_idx = vertex_start + i * 2u;
        let idx_offset = index_start + i * 6u;
        
        // First triangle
        output_indices[idx_offset + 0u] = base_idx;
        output_indices[idx_offset + 1u] = base_idx + 1u;
        output_indices[idx_offset + 2u] = base_idx + 2u;
        
        // Second triangle
        output_indices[idx_offset + 3u] = base_idx + 1u;
        output_indices[idx_offset + 4u] = base_idx + 3u;
        output_indices[idx_offset + 5u] = base_idx + 2u;
    }
}

// Main compute shader - one thread per curve
@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let curve_idx = global_id.x;
    
    // Bounds check
    if (curve_idx >= arrayLength(&input_curves)) {
        return;
    }
    
    let curve = input_curves[curve_idx];
    var vertices: array<vec2<f32>, MAX_SEGMENTS>;
    var segment_count = 0u;
    
    // Tessellate based on curve type
    switch (curve.curve_type) {
        case 1u: {  // Circle
            let center = curve.control_points[0];
            let radius = curve.parameters.x;
            let start_angle = 0.0;
            let end_angle = 2.0 * PI;
            
            let curvature = calculate_curvature_circle(radius);
            let arc_length = 2.0 * PI * radius;
            segment_count = calculate_segment_count(curvature, arc_length);
            
            for (var i = 0u; i < segment_count; i = i + 1u) {
                let t = f32(i) / f32(segment_count - 1u);
                vertices[i] = eval_circle(center, radius, start_angle, end_angle, t);
            }
        }
        case 2u: {  // Arc
            let center = curve.control_points[0];
            let radius = curve.parameters.x;
            let start_angle = curve.parameters.y;
            let end_angle = curve.parameters.z;
            
            let curvature = calculate_curvature_circle(radius);
            let arc_length = abs(end_angle - start_angle) * radius;
            segment_count = calculate_segment_count(curvature, arc_length);
            
            for (var i = 0u; i < segment_count; i = i + 1u) {
                let t = f32(i) / f32(segment_count - 1u);
                vertices[i] = eval_circle(center, radius, start_angle, end_angle, t);
            }
        }
        case 3u: {  // Ellipse
            let center = curve.control_points[0];
            let major_axis = curve.control_points[1];
            let minor_ratio = curve.parameters.x;
            let start_angle = curve.parameters.y;
            let end_angle = curve.parameters.z;
            
            // Use average curvature for segment calculation
            let major_length = length(major_axis);
            let minor_length = major_length * minor_ratio;
            let avg_curvature = (calculate_curvature_ellipse(major_length, minor_length, 0.0) +
                                calculate_curvature_ellipse(major_length, minor_length, PI * 0.5)) * 0.5;
            let arc_length = PI * (major_length + minor_length);  // Approximate
            segment_count = calculate_segment_count(avg_curvature, arc_length);
            
            for (var i = 0u; i < segment_count; i = i + 1u) {
                let t = f32(i) / f32(segment_count - 1u);
                vertices[i] = eval_ellipse(center, major_axis, minor_ratio, start_angle, end_angle, t);
            }
        }
        case 4u: {  // Bézier (quadratic or cubic)
            let p0 = curve.control_points[0];
            let p1 = curve.control_points[1];
            let p2 = curve.control_points[2];
            let p3 = curve.control_points[3];
            let is_cubic = curve.parameters.x > 2.5;
            
            // Use fixed segment count for Bézier (could be improved with curvature analysis)
            segment_count = u32(curve.lod_level * 32.0);
            segment_count = clamp(segment_count, MIN_SEGMENTS, MAX_SEGMENTS);
            
            for (var i = 0u; i < segment_count; i = i + 1u) {
                let t = f32(i) / f32(segment_count - 1u);
                if (is_cubic) {
                    vertices[i] = eval_bezier_cubic(p0, p1, p2, p3, t);
                } else {
                    vertices[i] = eval_bezier_quadratic(p0, p1, p2, t);
                }
            }
        }
        default: {  // Line or unknown
            vertices[0] = curve.control_points[0];
            vertices[1] = curve.control_points[1];
            segment_count = 2u;
        }
    }
    
    // Generate geometry from tessellated vertices
    if (segment_count >= 2u) {
        generate_line_strip(vertices, segment_count, curve.color, curve.width);
    }
}

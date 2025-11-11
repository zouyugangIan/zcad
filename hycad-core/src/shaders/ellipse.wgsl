// Ellipse shader with GPU-native parametric rendering using implicit equations
// This shader renders ellipses directly in the fragment shader without tessellation
// Supports arbitrary rotation and aspect ratios

struct ViewUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> view: ViewUniform;

struct VertexInput {
    @location(0) position: vec2<f32>,  // Quad vertex position (-1 to 1)
}

struct InstanceInput {
    @location(1) center: vec2<f32>,
    @location(2) major_axis: vec2<f32>,  // Major axis vector (defines rotation and length)
    @location(3) minor_axis_ratio: f32,  // Ratio of minor to major axis
    @location(4) color: vec4<f32>,
    @location(5) width: f32,
    @location(6) start_angle: f32,  // For elliptical arcs
    @location(7) end_angle: f32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local_pos: vec2<f32>,  // Position in ellipse local space
    @location(2) major_length: f32,
    @location(3) minor_length: f32,
    @location(4) rotation: f32,
    @location(5) width: f32,
    @location(6) start_angle: f32,
    @location(7) end_angle: f32,
}

@vertex
fn vs_main(
    vertex: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;
    
    // Calculate major axis length and rotation
    let major_length = length(instance.major_axis);
    let minor_length = major_length * instance.minor_axis_ratio;
    let rotation = atan2(instance.major_axis.y, instance.major_axis.x);
    
    // Create bounding box for the ellipse
    let max_radius = max(major_length, minor_length) + instance.width;
    
    // Scale quad to ellipse bounding box
    let world_pos = instance.center + vertex.position * max_radius;
    
    out.clip_position = view.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    out.color = instance.color;
    out.local_pos = vertex.position * max_radius;
    out.major_length = major_length;
    out.minor_length = minor_length;
    out.rotation = rotation;
    out.width = instance.width;
    out.start_angle = instance.start_angle;
    out.end_angle = instance.end_angle;
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Rotate local position to ellipse coordinate system
    let cos_rot = cos(-in.rotation);
    let sin_rot = sin(-in.rotation);
    let rotated_x = in.local_pos.x * cos_rot - in.local_pos.y * sin_rot;
    let rotated_y = in.local_pos.x * sin_rot + in.local_pos.y * cos_rot;
    
    // Implicit ellipse equation: (x/a)² + (y/b)² = 1
    // Distance from ellipse boundary
    let normalized_x = rotated_x / in.major_length;
    let normalized_y = rotated_y / in.minor_length;
    let implicit_value = normalized_x * normalized_x + normalized_y * normalized_y;
    
    // Calculate distance to ellipse boundary (approximate)
    let distance_factor = sqrt(implicit_value);
    let distance = (distance_factor - 1.0) * min(in.major_length, in.minor_length);
    
    // Check if point is within angular range (for elliptical arcs)
    let angle = atan2(rotated_y, rotated_x);
    let is_full_ellipse = abs(in.end_angle - in.start_angle) >= 6.28; // ~2π
    
    var in_angular_range = true;
    if (!is_full_ellipse) {
        // Normalize angles to [0, 2π]
        var normalized_angle = angle;
        if (normalized_angle < 0.0) {
            normalized_angle = normalized_angle + 6.283185307;
        }
        
        var start = in.start_angle;
        var end = in.end_angle;
        
        // Handle angle wrapping
        if (start > end) {
            in_angular_range = normalized_angle >= start || normalized_angle <= end;
        } else {
            in_angular_range = normalized_angle >= start && normalized_angle <= end;
        }
    }
    
    if (!in_angular_range) {
        discard;
    }
    
    // Ellipse outline rendering with anti-aliasing
    let half_width = in.width * 0.5;
    let edge_width = 1.0;
    
    let inner_alpha = smoothstep(-half_width - edge_width, -half_width, distance);
    let outer_alpha = 1.0 - smoothstep(half_width, half_width + edge_width, distance);
    let alpha = inner_alpha * outer_alpha;
    
    if (alpha <= 0.0) {
        discard;
    }
    
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

// Frustum culling compute shader
// Performs AABB-frustum intersection tests on GPU

struct AABB {
    min: vec2<f32>,
    max: vec2<f32>,
}

struct ViewFrustum {
    planes: array<vec4<f32>, 4>,  // left, right, bottom, top
}

struct DrawIndexedIndirectArgs {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

struct CountUniform {
    instance_count: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

@group(0) @binding(0) var<storage, read> aabbs: array<AABB>;
@group(0) @binding(1) var<storage, read_write> visibility: array<u32>;
@group(0) @binding(2) var<storage, read_write> indirect: DrawIndexedIndirectArgs;
@group(0) @binding(3) var<uniform> frustum: ViewFrustum;
@group(0) @binding(4) var<uniform> counts: CountUniform;

// Test if AABB intersects frustum
fn aabb_frustum_intersect(aabb: AABB) -> bool {
    let center = (aabb.min + aabb.max) * 0.5;
    let extents = (aabb.max - aabb.min) * 0.5;

    // Test against each frustum plane
    for (var i = 0u; i < 4u; i = i + 1u) {
        let plane = frustum.planes[i];
        let normal = plane.xy;
        let d = plane.z;

        // Distance from center to plane
        let dist = dot(normal, center) + d;
        
        // Projected radius
        let radius = dot(abs(normal), extents);

        // If center is outside plane by more than radius, AABB is outside
        if (dist < -radius) {
            return false;
        }
    }
    return true;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let idx = global_id.x;
    
    // Bounds check
    if (idx >= counts.instance_count) {
        return;
    }

    let aabb = aabbs[idx];
    let visible = aabb_frustum_intersect(aabb);

    // Store visibility result
    visibility[idx] = select(0u, 1u, visible);

    // Atomically increment instance count if visible
    if (visible) {
        atomicAdd(&indirect.instance_count, 1u);
    }
}

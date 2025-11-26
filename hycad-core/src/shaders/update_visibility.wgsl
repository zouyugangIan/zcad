// Layer visibility update compute shader
// Updates instance visibility based on layer visibility flags

struct InstanceInfo {
    layer_id: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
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
    layer_count: u32,
    _pad0: u32,
    _pad1: u32,
}

@group(0) @binding(0) var<storage, read> instances: array<InstanceInfo>;
@group(0) @binding(1) var<storage, read> layer_visibility: array<u32>;
@group(0) @binding(2) var<storage, read_write> visibility: array<u32>;
@group(0) @binding(3) var<storage, read_write> indirect: DrawIndexedIndirectArgs;
@group(0) @binding(4) var<uniform> counts: CountUniform;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let idx = global_id.x;
    
    // Bounds check
    if (idx >= counts.instance_count) {
        return;
    }

    let instance = instances[idx];
    let layer_id = instance.layer_id;
    
    // Check layer visibility (bounds check)
    var visible = false;
    if (layer_id < counts.layer_count) {
        visible = layer_visibility[layer_id] != 0u;
    }

    // Store visibility result
    visibility[idx] = select(0u, 1u, visible);

    // Atomically increment instance count if visible
    if (visible) {
        atomicAdd(&indirect.instance_count, 1u);
    }
}

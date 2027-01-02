// Three dispatches preserve alpha draw order. A single atomic allocator
// would interleave overlapping strokes differently on successive frames.
struct AABB { min: vec2<f32>, max: vec2<f32> }
struct Frustum { planes: array<vec4<f32>,4> }
struct DrawArgs {
    index_count: u32, instance_count: u32, first_index: u32,
    base_vertex: i32, first_instance: u32,
}
struct Counts { total:u32, lines:u32, groups:u32, _pad:u32 }

@group(0) @binding(0) var<storage,read> bounds: array<AABB>;
@group(0) @binding(1) var<storage,read_write> visible: array<u32>;
@group(0) @binding(2) var<storage,read_write> draws: array<DrawArgs>;
@group(0) @binding(3) var<uniform> frustum: Frustum;
@group(0) @binding(4) var<uniform> counts: Counts;
// One encoded local rank per item followed by one offset per workgroup.
@group(0) @binding(5) var<storage,read_write> scratch: array<u32>;
var<workgroup> scan: array<u32,128>;

fn intersects(b: AABB) -> bool {
    for (var i=0u; i<4u; i++) {
        let p=frustum.planes[i];
        let corner=select(b.min,b.max,p.xy>=vec2<f32>(0.0));
        if (dot(p.xy,corner)+p.z < 0.0) { return false; }
    }
    return true;
}

fn inclusive(lane:u32, value:u32) -> u32 {
    scan[lane]=value;
    workgroupBarrier();
    for (var stride=1u; stride<128u; stride*=2u) {
        var add=0u;
        if (lane>=stride) { add=scan[lane-stride]; }
        workgroupBarrier();
        scan[lane]+=add;
        workgroupBarrier();
    }
    return scan[lane];
}

@compute @workgroup_size(128)
fn classify(@builtin(global_invocation_id) id:vec3<u32>, @builtin(local_invocation_index) lane:u32) {
    let i=id.x;
    var hit=0u;
    if (i<counts.total) { hit=select(0u,1u,intersects(bounds[i])); }
    let rank=inclusive(lane,hit);
    if (i<counts.total) { scratch[i]=(rank<<1u)|hit; }
    if (lane==127u) { scratch[counts.total+i/128u]=rank; }
}

// A single workgroup scans contiguous runs of group totals. No assumption
// that a single workgroup covers all groups (e.g. a million input items).
@compute @workgroup_size(128)
fn offsets(@builtin(local_invocation_index) lane:u32) {
    let n=(counts.groups+127u)/128u;
    let end=min(counts.groups,(lane+1u)*n);
    var sum=0u;
    for (var i=lane*n; i<end; i++) { sum+=scratch[counts.total+i]; }
    var offset=inclusive(lane,sum)-sum;
    for (var i=lane*n; i<end; i++) {
        let length=scratch[counts.total+i];
        scratch[counts.total+i]=offset;
        offset+=length;
    }
}

fn rank_at(i:u32) -> u32 {
    return scratch[counts.total+i/128u]+(scratch[i]>>1u);
}

@compute @workgroup_size(128)
fn scatter(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;
    if (i>=counts.total) {return;}
    if (i==0u) {
        var lines=0u;
        if (counts.lines>0u) { lines=rank_at(counts.lines-1u); }
        visible[0]=lines;
        draws[0].instance_count=lines;
        draws[1].instance_count=rank_at(counts.total-1u)-lines;
    }
    if ((scratch[i]&1u)!=0u) {
        // Slot zero is the start offset for circles. Both vertex shaders
        // use local indices into their own resident, untessellated buffers.
        visible[rank_at(i)]=select(i,i-counts.lines,i>=counts.lines);
    }
}

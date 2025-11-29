# Gemini's zcad Technical Roadmap (2025 Edition)

## 1. Executive Summary

This document outlines a comprehensive technical roadmap for `zcad` (based on `hycad-core`), aiming to transition the project from a prototype 2D renderer to a professional-grade, cloud-native CAD platform. 

The roadmap identifies critical architectural deficiencies and feature gaps compared to industry standards (e.g., AutoCAD, MicroStation) and leverages the strengths of the modern Rust ecosystem (wgpu, glam, lyon, etc.) to propose robust solutions.

### Core Objectives
1.  **Precision:** Solve floating-point limitations inherent in GPU rendering for large-scale engineering coordinates.
2.  **Completeness:** Implement missing geometry kernels (NURBS) and Boolean operations essential for drafting.
3.  **Performance:** Optimize for massive datasets (100k+ entities) via advanced spatial indexing and GPU instancing.
4.  **Quality:** Achieve industry-standard visual fidelity with anti-aliased, weighted, and patterned lines.

---

## 2. High-Priority Features & Specifications

### 2.1. Large Coordinate Precision (LCP) Handling
**Severity:** Critical 🛑  
**Status:** Missing  
**Target:** `hycad-core/src/renderer.rs`, `shaders/*.wgsl`

#### 2.1.1. Problem Statement
Engineering drawings often use Geodetic coordinates (e.g., UTM) with values exceeding $10^6$. Standard `f32` floats in GPUs (IEEE 754) lose precision around $10^5$, causing "vertex jittering" (vertices wobbling during camera movement) and "z-fighting" artifacts.

#### 2.1.2. Proposed Solution: Relative-To-Center (RTC)
Adopt the **RTC (Relative To Center)** technique, widely used in engines like Unreal Engine 5 and Cesium.

*   **CPU Side:** 
    *   Maintain a `Camera.position_high` (f64) vector.
    *   During render preparation, subtract this high-precision camera position from all entity coordinates: `vertex_relative = vertex_world (f64) - camera_world (f64)`.
    *   Upload `vertex_relative` (which is now small and fits in f32) to the GPU.
*   **GPU Side:**
    *   The Vertex Shader receives `vec3<f32>` relative positions.
    *   Standard MVP matrices operate on these small values without precision loss.

#### 2.1.3. Tasks
- [ ] **Task LCP-1:** Refactor `Vertex` struct in `hycad-core` to support dynamic origin rebasing.
- [ ] **Task LCP-2:** Update `UniformBuffer` to exclude large translation components from the View Matrix.
- [ ] **Task LCP-3:** Implement `f64` subtract logic in `BatchManager` before buffer upload.
- [ ] **Task LCP-4:** Verify stability with test case coordinates at (500,000, 500,000).

---

### 2.2. NURBS Geometry Kernel
**Severity:** High 🔥  
**Status:** Skeleton Only  
**Target:** `hycad-core/src/geometry_kernel.rs`

#### 2.2.1. Problem Statement
The current `Entity::Spline` stores data but lacks an evaluation implementation. Splines imported from DXF/DWG disappear or must be heavily tessellated, losing their mathematical definition.

#### 2.2.2. Proposed Solution
Implement a non-uniform rational B-spline evaluator using `glam` for SIMD acceleration.

*   **Algorithms:**
    *   **De Boor's Algorithm:** For stable point evaluation.
    *   **Adaptive Tessellation:** Compute discretization error to dynamically determine segment count based on `view_scale`.
    *   **Derivatives:** Calculate 1st and 2nd derivatives for tangent/normal snapping.

#### 2.2.3. Tasks
- [ ] **Task NURBS-1:** Implement `NurbsCurve` struct with `knots`, `weights`, `control_points`, and `degree`.
- [ ] **Task NURBS-2:** Implement `evaluate(u) -> Point` and `evaluate_tangent(u) -> Vector` methods.
- [ ] **Task NURBS-3:** Integrate into `GeometryKernel::adaptive_subdivide_curve` to generate renderable vertices for `Entity::Spline`.
- [ ] **Task NURBS-4:** Create `test_nurbs_accuracy` ensuring continuity at knot insertions.

---

### 2.3. Advanced Line Rendering (Tessellation)
**Severity:** Medium (Visual Quality) 👁️  
**Status:** Basic `LineList`  
**Target:** `hycad-core/src/renderer.rs`

#### 2.3.1. Problem Statement
`wgpu::PrimitiveTopology::LineList` renders 1px wide aliased lines. CAD drawings require:
*   Variable lineweights (e.g., 0.5mm, 2.0mm).
*   Line patterns (Dashed, Center, Phantom).
*   Clean joints (Miter, Bevel, Round) and caps.

#### 2.3.2. Proposed Solution
Integrate **`lyon`** (specifically `lyon_tessellation`) to triangulate thick lines into triangle strips on the CPU.

*   **Pipeline:**
    1.  **Path Building:** Convert `Entity` (Line, Arc, Polyline) into `lyon::path::Path`.
    2.  **Stroke Tessellation:** Use `StrokeOptions` (width, cap, join) to generate mesh buffers (vertices + indices).
    3.  **Patterning:** Handle dash patterns either via `lyon`'s dash generator or (preferred for performance) via UV coordinates in the Shader.

#### 2.3.3. Tasks
- [ ] **Task VIS-1:** Add `lyon` dependency to `hycad-core`.
- [ ] **Task VIS-2:** Create `TessellationCache` to store generated meshes and avoid re-tessellating static geometry.
- [ ] **Task VIS-3:** Implement `Entity` to `Path` conversion traits.
- [ ] **Task VIS-4:** Upgrade render pipeline to use `TriangleList` instead of `LineList`.

---

### 2.4. Geometric Boolean & Offset Operations
**Severity:** Medium (Editing Capability) 🔧  
**Status:** Missing  
**Target:** `hycad-commands/src/*`, `hycad-core/src/geometry_processor.rs`

#### 2.4.1. Problem Statement
Users cannot perform essential drafting operations like "Offset Polyline" or "Trim Intersecting Lines". These require complex geometric intersection and loop finding algorithms.

#### 2.4.2. Proposed Solution
Integrate **`cavalier_contours`** (a high-performance Pure Rust library for 2D polylines).

*   **Capabilities:**
    *   Parallel offset generation (inflate/deflate).
    *   Boolean operations (Union, Difference, Intersection).
    *   Self-intersection removal.

#### 2.4.3. Tasks
- [ ] **Task EDIT-1:** Create a bridge between `hycad`'s `Entity::Polyline` and `cavalier_contours`' `Polyline`.
- [ ] **Task EDIT-2:** Implement `OffsetCommand` using the library.
- [ ] **Task EDIT-3:** Implement `Hatch` boundary analysis (finding islands within loops) using Boolean Difference.

---

### 2.5. Dynamic Spatial Indexing
**Severity:** Medium (Performance) ⚡  
**Status:** Static `rstar`  
**Target:** `hycad-core/src/spatial_index.rs`

#### 2.5.1. Problem Statement
Standard R-Trees (`rstar`) are optimized for static queries. In a CAD editor, entities move, scale, and delete frequently. Rebuilding the entire tree per frame is O(N log N) and causes stuttering.

#### 2.5.2. Proposed Solution
Implement a **Dynamic BVH (Bounding Volume Hierarchy)** or **Loose Quadtree**.

*   **Strategy:**
    *   **Tree Refitting:** When an object moves slightly, update its AABB and propagate bounds up the tree (O(log N)) instead of rebuilding.
    *   **Frustum Culling:** Use the index to query only objects within the current camera view + buffer zone before submission to the renderer.

#### 2.5.3. Tasks
- [ ] **Task PERF-1:** abstract the `SpatialIndex` trait to allow swapping implementations.
- [ ] **Task PERF-2:** Implement View Frustum Query in the spatial index.
- [ ] **Task PERF-3:** Connect Camera `ViewMatrix` updates to the culling pipeline to reduce Draw Calls.

---

## 3. Architecture Overview Diagram

```mermaid
graph TD
    subgraph "Data Layer (hycad-core-types)"
        EntityEnum[Entity Enum]
        GeoData[GeometryData]
        GeoData --> EntityEnum
    end

    subgraph "Kernel Layer (hycad-core)"
        Kernel[Geometry Kernel]
        NURBS[NURBS Evaluator]
        Boolean[Boolean Ops (cavalier)]
        Spatial[Spatial Index (BVH)]
        
        Kernel --> NURBS
        Kernel --> Boolean
        Kernel --> Spatial
    end

    subgraph "Render Layer (wgpu)"
        Tessellator[Lyon Tessellator]
        RTC[RTC Transform]
        Instancing[GPU Instancing]
        
        Tessellator --> RTC
        RTC --> Instancing
        Instancing --> WGPU[WebGPU Context]
    end

    subgraph "Command Layer"
        Cmd[Command Manager]
        Snap[Snapping System]
        
        Cmd --> Snap
        Snap --> Kernel
    end

    GeoData --> Kernel
    Kernel --> Tessellator
```

## 4. Roadmap Timeline (Estimated)

| Phase | Focus | Key Deliverables |
| :--- | :--- | :--- |
| **Phase 1** | **Stability** | Large Coordinate Fix (RTC), Basic Spatial Culling |
| **Phase 2** | **Geometry** | NURBS Implementation, Spline Rendering |
| **Phase 3** | **Visuals** | Lyon Integration, Lineweight/Pattern Support |
| **Phase 4** | **Tools** | Offset/Trim (Boolean Ops), Snapping V2 |
| **Phase 5** | **Optimization** | GPU Instancing, Zero-Copy Serialization |

---

*Generated by Gemini Agent for zcad project.*

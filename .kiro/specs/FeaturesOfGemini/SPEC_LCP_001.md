# Feature Specification: Large Coordinate Precision (LCP)

## 1. Background

### 1.1 The "Jitter" Problem
In 3D graphics APIs (OpenGL, DirectX, WebGPU), the standard floating-point type is `f32` (IEEE 754 single-precision). An `f32` has 23 bits of mantissa, providing approximately 7 decimal digits of precision.

When coordinates exceed roughly 100,000 ($10^5$), the distance between representable floating-point numbers becomes noticeable.
*   At 100,000, precision is ~0.01 (1 cm).
*   At 1,000,000, precision is ~0.125 (12.5 cm).

In a CAD drawing (e.g., a city map in UTM coordinates), a line endpoint might be at `(500000.123, 4000000.456)`.
If passed directly to the GPU as `f32`, `500000.123` becomes `500000.12`. The 3mm error is visible as:
1.  **Jittering:** As the camera moves, the rounding error changes, causing vertices to "dance".
2.  **Vertex Collapse:** Close vertices merge into one.
3.  **Snap Failure:** CPU calculations (f64) say points match, but GPU rendering shows a gap.

## 2. Technical Solution: Relative-To-Center (RTC)

The standard solution for handling large worlds in game engines and GIS is **Relative-To-Center (RTC)** rendering.

### 2.1 Concept
Instead of transforming World Space to Clip Space in one step on the GPU, we perform a high-precision translation on the CPU.

$$ P_{relative} = P_{world} - P_{camera\_center} $$

Since $P_{world}$ and $P_{camera\_center}$ are both large `f64` values, their difference $P_{relative}$ is small (within the view range) and fits perfectly into `f32`.

### 2.2 Architecture Changes

#### A. Data Structures (`vertex.rs`)
The raw vertex data in buffers must still store the full precision or use a chunking system. For `zcad`, since we are dynamically generating meshes, we can adopt a hybrid approach:
1.  Keep `Entity` data in `f64`.
2.  When generating render batches (`BatchManager`), transform vertices to be relative to a "Batch Origin".

However, a simpler approach for immediate implementation is **Uniform-based RTC**:

1.  **Vertex Buffer:** Stores `f32` coordinates relative to a "Tile" or "Chunk" origin (or just keep using f32 if we rebase every frame, but rebasing every frame is slow for static buffers).
    *   *Better Strategy for CAD:* Store vertices in `f32` relative to the **Entity's Bounding Box Center**. The Entity's Center is stored in `f64`.

**Revised Strategy: Model Matrix Separation**
$$ V_{clip} = M_{proj} \cdot M_{view} \cdot (M_{model\_translate\_high} + V_{local\_f32}) $$

Actually, for batching lines, we often don't have individual model matrices.
**Selected Strategy: Global Camera Rebasing (RTC via Uniforms)**

1.  **CPU:**
    *   Maintain `Camera.position` as `DVec2` (f64).
    *   Calculate `view_matrix` using `Camera.position`.
    *   **Critical Step:** Identify the "RTC Origin". Usually, this is the `Camera.position` snapped to a grid or simply the current camera position.
    *   Let `rtc_origin = camera.position`.
    *   When updating dynamic geometry buffers (e.g., tessellating a line):
        *   `vertex_gpu.position = (vertex_world - rtc_origin).as_vec3()`
    *   **Note:** This requires re-uploading vertices if `rtc_origin` changes significantly.
    *   **Optimization:** Only update `rtc_origin` when the camera moves far (e.g., > 10,000 units). Then shift all static geometry? No, that's too expensive.

**Best Strategy for zcad (Immediate Mode / Hybrid):**

Modify the `ViewUniform` to include a `camera_high` and `camera_low`? No.

**The "Floating Origin" Pattern:**
1.  **World Space:** `f64` everywhere in CPU.
2.  **Render Origin:** Define a global `render_origin` (f64) that is roughly at the center of the current drawing.
3.  **Vertex Upload:** All vertices uploaded to GPU are `(vertex_world - render_origin).cast::<f32>()`.
4.  **View Matrix:** The view matrix is calculated relative to `render_origin`, not (0,0,0).
    *   `view_translation = camera_position - render_origin`.
5.  **Result:** GPU works with small numbers.
6.  **Update:** If the camera moves too far (> 10km) from `render_origin`, we trigger a "Rebase":
    *   Update `render_origin = camera_position`.
    *   **Re-upload** all active vertex buffers.
    *   *Trade-off:* Pause frame during rebase, but perfect precision.

### 2.3 Implementation Plan

#### Task 1: Define Rebase Threshold
*   File: `hycad-core/src/renderer.rs`
*   Constant: `const REBASE_THRESHOLD: f64 = 10000.0;`
*   State: `current_render_origin: Point2D`

#### Task 2: Modify Batch Generation
*   File: `hycad-core/src/batch_manager.rs`
*   Logic: When converting `Entity` to `Vertex`, apply:
    ```rust
    let x = (entity.x - render_origin.x) as f32;
    let y = (entity.y - render_origin.y) as f32;
    ```

#### Task 3: Modify Camera Uniforms
*   File: `hycad-core/src/renderer.rs` -> `update_view_uniform`
*   Logic:
    ```rust
    // The camera looks at `render_origin` as if it were (0,0)
    let relative_cam_pos = camera.position - render_origin;
    let view_matrix = Mat4::look_at(relative_cam_pos, ...);
    ```

## 3. Verification

### Test Case: "The Deep Field"
1.  Create a Line from `(10,000,000, 0)` to `(10,000,100, 0)`.
2.  Create a Text label at `(10,000,050, 10)`.
3.  Zoom in to show 1 unit of width on screen.
4.  Pan the camera.
5.  **Pass Criteria:** The line and text must remain rock-steady relative to the screen edges. No shaking.
6.  **Fail Criteria:** The line jumps pixels as camera pans slowly.

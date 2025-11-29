# Feature Specification: High-Quality Line Rendering (Lyon)

## 1. Visual Quality Gap

Current rendering uses `wgpu::PrimitiveTopology::LineList`.
*   **Pros:** Fast, built-in.
*   **Cons:**
    *   Fixed 1px width (on most modern drivers/hardware).
    *   Aliased (jagged edges).
    *   No joints (corners are disjointed pixels).
    *   No caps (endpoints are square/undefined).

Professional CAD software renders lines as **geometry** (triangles) to support:
*   Physical widths (e.g., "0.5mm on paper").
*   Zoom-independent widths (e.g., "3 pixels on screen").
*   Anti-aliasing (via AA buffer or shader edge smoothing).

## 2. Solution: CPU Tessellation via Lyon

We will use `lyon_tessellation` to generate triangle meshes for lines.

### 2.1 Workflow

1.  **Input:** `Entity` (e.g., a Polyline with 5 points).
2.  **Builder:** Create a `lyon::path::Path`.
3.  **Options:** Configure `StrokeOptions`.
    *   `line_width`: Calculated based on `Entity.lineweight` + `View.scale`.
    *   `start_cap`: `Round` or `Butt`.
    *   `end_cap`: `Round` or `Butt`.
    *   `line_join`: `Miter` or `Round`.
4.  **Tessellate:** `Tessellator::tessellate_path` -> `VertexBuffers<Point, u16>`.
5.  **Upload:** Copy vertices/indices to the main GPU buffers.

### 2.2 Handling Lineweights

CAD has two types of lineweights:
1.  **Non-Scaling (Cosmetic):** "Show this line as 2 pixels wide regardless of zoom." (Default for editing).
2.  **Scaling (Physical):** "This line is 0.5 meters wide." (For walls, roads).

**Implementation Strategy:**
Since we are baking geometry on CPU, we must decide when to re-tessellate.
*   **Physical Widths:** Tessellate once. The width scales naturally with the view matrix.
*   **Cosmetic Widths:** strictly speaking, require re-tessellation every time zoom changes. **This is too slow.**

**Hybrid Approach (Shader Expanded):**
Instead of full triangulation for cosmetic lines, we can use **Instanced Quads** or **Geometry Shader** (if supported, but WebGPU doesn't support GS).

**Better Approach for WebGPU (Polyline Expansion in Vertex Shader):**
Store the line path as points. In Vertex Shader, expand each point into 2 vertices (left/right) based on screen-space width.
*   *Complexity:* Handling joints (miter) in Vertex Shader is very hard without adjacency information.

**Selected Approach: Lyon + Retessellation (for now)**
For a prototype, we will use Lyon.
*   If `lineweight` is "ByLayer" (usually cosmetic), we might fix it to a world-space size that looks good at default zoom, or accept that it scales.
*   *Refinement:* Most CAD engines actually render editing lines as 1px hairline (using LineList) for speed, and only use "Print Preview" mode for thick lines.
*   **Decision:** We will support **both**.
    *   **Draft Mode:** Use `LineList` (fast, 1px).
    *   **High Quality / Print Mode:** Use `Lyon` tessellation.

## 3. Tasks

### Task 1: Dependency
Add `lyon = "1.0"` to `hycad-core/Cargo.toml`.

### Task 2: Path Conversion Trait
```rust
trait ToLyonPath {
    fn to_path(&self) -> lyon::path::Path;
}
```
Implement for Line, Arc, Polyline, Spline.

### Task 3: Renderer Mode Switch
Add `RenderQuality` enum to `Renderer`:
*   `Fast`: Maps to `LineList`.
*   `High`: Maps to `TriangleList` (Tessellated).

### Task 4: Dashed Lines
Use `lyon_algorithms::walk::walk_along_path` or `lyon`'s dash generator to output separate path segments for dashed lines. This is superior to shader-based dashing for corner correctness.

# CADCraft core used by HyCAD

Source: https://github.com/storytold/cadcraft
Revision: a3d9348f63c2ad35391cc93980dc7ee7366f2ad6 (0.17.0)
License: MIT OR Apache-2.0; original license files and NOTICE are retained.

Only the geometry, color, DXF, document, constraints, fonts, render semantics,
command engine and DXF mapping libraries are included. No application UI, brand
assets, native DWG bridge, PDF backend or external fonts are copied.

craft-docpath is from https://github.com/storytold/craft-libs at
92d392cff132eaf53e13afff77f38b5c11b73aa0 under MIT OR Apache-2.0.

Local changes:
- Undo/redo restores the selection paired with the restored document, filtering
  handles that no longer exist, so subsequent edits use the matching snapshot.
- Ordinary errors restore the document, interactive errors expose a typed
  failure while keeping the prompt, and semantic no-ops preserve redo history.
- Arc endpoint STRETCH uses the same three-point reconstruction as endpoint
  grips; 3D polylines and splines stretch their selected vertices.
- Pointer Shift temporarily reverses TRIM/EXTEND, and failed trim steps roll back.
- Dimension geometry uses per-entity style overrides as well as text overrides.
- Invalid 2P/3P circle points are rejected before advancing the prompt machine.
- EntityStore equality reuses COW chunk and entity identity where possible.
- REGEN and REGENALL request a display rebuild. REDRAW requests a repaint.
- Cursor-anchored zoom and world/pixel conversions share the same view math.
  Window zoom fits the two corners in the current screen axes.
- A line shorter than one linetype period is drawn as a continuous stroke.
- HATCH polyline boundaries accept explicit zero bulges with the bulge flag unset.
  Spline boundaries in older files retain their contiguous knot and control points
  when the DXF omits their counts.
- DXF sections accept streamed tags and borrow record bodies. Mapping can resume between entity, object and placement batches. The tag reader, handle scan,
  compound records and final reference fixes are shared with synchronous reads.
- Unedited hatch edge groups and native dimension context dictionaries survive
  DXF export. Display, bounds and selection resolve the current scale's block.
- Interactive viewports retain clipped model handles for picking and snapping.
  Quick Select previews counts and filters locked or invisible objects.
- Paper-space undo follows edited objects. Hosts may set read-only viewports.
  Rotated crossing and polygon windows include boundaries and filled interiors.
- Block expansion stops on cycles. The plot display list reports unrepresentable
  objects so the host can refuse a partial drawing.
- Workspace dependencies are restricted to those used by the included libraries.
- Upstream standalone test suites and applications are excluded. HyCAD tests the
  public runtime boundary; upstream source unit tests remain with their code.

The core has one document and one command history per open drawing. HyCAD's
Scene and GPU data are projections, never a second editing database.

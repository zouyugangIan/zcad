# HyCAD glyphon adapter

This directory vendors the source of `glyphon 0.11.0`, the released version
paired with `cosmic-text 0.18` and `wgpu 29` in HyCAD's July 2026 rendering
baseline.

HyCAD draws text in its shared WGPU frame graph. The local adapter keeps
the upstream license files and adds the following capabilities.

- `CadBuffer` in `src/cad_layout.rs` shapes each paragraph at a fixed em,
  applies per-run width and tracking to advances, then asks cosmic-text to
  wrap the paragraph. FIT scales the baseline to the two endpoints. ALIGNED
  scales the height as well.
- `TextArea` carries a CAD buffer and a screen-space rotation around an
  explicit pivot. The instance data and shader apply that rotation after
  local alignment.
- `src/outline.rs` applies the same width and shear to ink bounds, zeno
  masks and oversized glyph meshes. The atlas key includes both transforms,
  including during page growth. Untransformed glyphs keep the Swash path.
- Bounded atlas pages draw in order within one pass. Instance buffers grow
  with `Queue::write_buffer` to support browsers that reject large buffers
  created with `mappedAtCreation`.

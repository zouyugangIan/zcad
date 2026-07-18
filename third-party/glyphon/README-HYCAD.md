# HyCAD glyphon adapter

This directory vendors the source of `glyphon 0.11.0`, the released version
paired with `cosmic-text 0.18` and `wgpu 29` in HyCAD's July 2026 rendering
baseline.

HyCAD's primary behavior change is a per-`TextArea` screen-space rotation around
an explicit pivot. The upstream API has no text transform field, while CAD
TEXT/MTEXT and dimension blocks require arbitrary rotation. The adapter also
grows its instance buffer with `Queue::write_buffer` instead of
`mappedAtCreation`; some browser WebGPU implementations reject otherwise-valid
large mapped buffers. Keeping these changes pinned here avoids a second font
atlas or Canvas overlay and preserves one WebGPU frame graph. Upstream license
files are retained verbatim.

Local changes are intentionally confined to:

- `TextTransform` and `TextArea::transform` in `src/lib.rs`;
- transform instance attributes in `src/cache.rs` and `src/shader.wgsl`;
- transform propagation and conservative clipping in `src/text_render.rs`.
- browser-safe instance-buffer growth in `src/text_render.rs`.

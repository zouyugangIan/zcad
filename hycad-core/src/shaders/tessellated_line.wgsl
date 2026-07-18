//! Tessellated line shader for high-quality rendering
//! 
//! This shader renders pre-tessellated triangle meshes from Lyon tessellation.
//! Used in High Quality render mode for accurate lineweights.

struct ViewUniform {
  projection: mat4x4<f32>,
  rotation: mat4x4<f32>,
  translation: vec4<f32>,
  viewport_size: vec2<f32>,
  _padding: vec2<f32>,
}
@group(0) @binding(0) var<uniform> view: ViewUniform;

struct VSIn {
  @location(0) position: vec2<f32>,
  @location(1) color: vec4<f32>,
}

struct VSOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(in: VSIn) -> VSOut {
  var out: VSOut;

  // Apply canonical view transform: Rotation -> view-space Translation -> Projection
  let pos_rot = view.rotation * vec4<f32>(in.position, 0.0, 1.0);
  let pos_view = pos_rot + vec4<f32>(view.translation.xy, 0.0, 0.0);
  let pos_clip = view.projection * pos_view;

  out.pos = pos_clip;
  out.color = in.color;

  return out;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
  return in.color;
}

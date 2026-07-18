struct ViewUniform {
  projection: mat4x4<f32>,
  rotation: mat4x4<f32>,
  translation: vec4<f32>,
  viewport_size: vec2<f32>,
  _padding: vec2<f32>,
}
@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(1) @binding(0) var<storage, read> visibility: array<u32>;

struct VSIn {
  @location(0) quad: vec2<f32>,
  @location(1) start: vec2<f32>,
  @location(2) end_: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) width: f32,
  @builtin(instance_index) instance_index: u32,
}

struct VSOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) color: vec4<f32>,
  @location(1) uv: vec2<f32>,
}

@vertex
fn vs_main(in: VSIn) -> VSOut {
  var out: VSOut;

  if (visibility[in.instance_index] == 0u) {
    out.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    out.color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    out.uv = in.quad;
    return out;
  }

  let start_rot = view.rotation * vec4<f32>(in.start, 0.0, 1.0);
  let end_rot = view.rotation * vec4<f32>(in.end_, 0.0, 1.0);
  let start_view = start_rot + vec4<f32>(view.translation.xy, 0.0, 0.0);
  let end_view = end_rot + vec4<f32>(view.translation.xy, 0.0, 0.0);
  let clip_start = view.projection * start_view;
  let clip_end = view.projection * end_view;
  let ndc_start = clip_start.xy / clip_start.w;
  let ndc_end = clip_end.xy / clip_end.w;

  let line_vec = ndc_end - ndc_start;
  let line_len = length(line_vec);
  let is_degenerate = line_len < 0.00001;
  let safe_len = select(line_len, 1.0, is_degenerate);
  let normalized_dir = line_vec / safe_len;
  let dir = select(normalized_dir, vec2<f32>(1.0, 0.0), is_degenerate);
  let perp = select(vec2<f32>(-dir.y, dir.x), vec2<f32>(0.0, 1.0), is_degenerate);

  let min_width_px = 1.0;
  let effective_width = max(in.width, min_width_px);
  let width_ndc = (effective_width / view.viewport_size.y) * 2.0;
  let t = (in.quad.x + 1.0) * 0.5;
  let extend_ndc = width_ndc * 0.5;
  let along_offset = dir * in.quad.x * extend_ndc;
  let perp_offset = perp * in.quad.y * width_ndc * 0.5;
  let center = ndc_start + (ndc_end - ndc_start) * t;
  let final_ndc = center + along_offset + perp_offset;

  out.pos = vec4<f32>(final_ndc, 0.0, 1.0);
  out.color = in.color;
  out.uv = in.quad;
  return out;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
  let edge_distance = abs(in.uv.y);
  let t = saturate(fma(edge_distance, 5.0, -4.0));
  let alpha = 1.0 - t * t * fma(-2.0, t, 3.0);
  return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

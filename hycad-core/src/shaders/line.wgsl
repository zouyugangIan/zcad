struct ViewUniform {
  projection: mat4x4<f32>,
  rotation: mat4x4<f32>,
  translation: vec4<f32>,
  viewport_size: vec2<f32>,
  _padding: vec2<f32>,
}
@group(0) @binding(0) var<uniform> view: ViewUniform;

struct VSIn {
  @location(0) quad: vec2<f32>,
  @location(1) start: vec2<f32>,
  @location(2) end_: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) width: f32,
}

struct VSOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) color: vec4<f32>,
  @location(1) uv: vec2<f32>,
}

@vertex
fn vs_main(in: VSIn) -> VSOut {
  var out: VSOut;

  // ═══════════════════════════════════════════════════════════════════════════
  // CANONICAL TRANSFORM ORDER (must match text_renderer_gpu.rs, text_renderer.rs)
  // ═══════════════════════════════════════════════════════════════════════════
  // P_clip = Projection * Rotation * (P_world + Translation)
  // 
  // Step 1: P_translated = P_world + Translation  (pan)
  // Step 2: P_rotated = Rotation * P_translated   (view rotation)
  // Step 3: P_clip = Projection * P_rotated       (orthographic projection)
  // ═══════════════════════════════════════════════════════════════════════════
  
  let start_trans = in.start + view.translation.xy;
  let end_trans = in.end_ + view.translation.xy;
  
  // Apply Rotation (around 0,0 of the translated view)
  let start_rot = view.rotation * vec4<f32>(start_trans, 0.0, 1.0);
  let end_rot = view.rotation * vec4<f32>(end_trans, 0.0, 1.0);

  // Apply Projection (Scale + Ortho)
  let clip_start = view.projection * start_rot;
  let clip_end = view.projection * end_rot;

  // Perspective divide to get NDC
  let ndc_start = clip_start.xy / clip_start.w;
  let ndc_end = clip_end.xy / clip_end.w;

  // Calculate line direction in NDC space
  let line_vec = ndc_end - ndc_start;
  let line_len = length(line_vec);

  // Handle degenerate lines (start == end) using select() to avoid branch divergence
  // This is more GPU-friendly than if/else branches
  let is_degenerate = line_len < 0.00001;
  let safe_len = select(line_len, 1.0, is_degenerate);
  let normalized_dir = line_vec / safe_len;
  
  // Use select() for branchless direction/perpendicular calculation
  let dir = select(normalized_dir, vec2<f32>(1.0, 0.0), is_degenerate);
  let perp = select(vec2<f32>(-dir.y, dir.x), vec2<f32>(0.0, 1.0), is_degenerate);

  // Convert line width from pixels to NDC
  // NDC range is -1 to 1 (total of 2), so pixel_to_ndc = 2.0 / viewport_size
  
  // FIX: Ensure minimum line width to prevent flickering/disappearing at low zoom (Task 1.3.3)
  let min_width_px = 1.0;
  let effective_width = max(in.width, min_width_px);
  let width_ndc = (effective_width / view.viewport_size.y) * 2.0;

  // Build quad: interpolate along line + offset perpendicular
  // quad.x: -1 to 1 (along line), quad.y: -1 to 1 (perpendicular)
  let t = (in.quad.x + 1.0) * 0.5;  // Convert -1..1 to 0..1

  // Extend quad slightly beyond endpoints to avoid gaps between segments
  let extend_ndc = width_ndc * 0.5;
  let along_offset = dir * in.quad.x * extend_ndc;
  let perp_offset = perp * in.quad.y * width_ndc * 0.5;

  let center = ndc_start + (ndc_end - ndc_start) * t;
  let final_ndc = center + along_offset + perp_offset;

  // Output position (w=1 for 2D orthographic)
  out.pos = vec4<f32>(final_ndc, 0.0, 1.0);
  
  // LOGARITHMIC DEPTH BUFFER IMPLEMENTATION (Task 1.3.3)
  // Note: Currently depth testing is disabled in pipeline for 2D optimization.
  // If depth testing is enabled in the future, uncomment the following:
  // let C = 1.0;
  // let far = 1.0e9;
  // // Compute log depth (requires gl_FragDepth in fragment shader or modifying z here)
  // // Since we use ortho with z=0, this is mostly for 3D mixing.
  // // out.pos.z = (log(C * out.pos.z + 1.0) / log(C * far + 1.0)) * out.pos.w;

  out.color = in.color;
  out.uv = in.quad;

  return out;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
  // Anti-aliased line edges using optimized smoothstep
  // smoothstep(edge0, edge1, x) = t*t*(3-2*t) where t = clamp((x-edge0)/(edge1-edge0), 0, 1)
  // For edge0=0.8, edge1=1.0: t = clamp((x-0.8)/0.2, 0, 1) = clamp(5*x - 4, 0, 1)
  let edge_distance = abs(in.uv.y);
  let t = saturate(fma(edge_distance, 5.0, -4.0));  // fma(a,b,c) = a*b+c, more efficient
  let alpha = 1.0 - t * t * fma(-2.0, t, 3.0);  // t*t*(3-2*t) = t*t*fma(-2,t,3)

  return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

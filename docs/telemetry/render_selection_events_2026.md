# Render/Selection Telemetry Contract (2026)

## Purpose

Define machine-readable events for selection/render reliability,
with low-cardinality metric tags and high-cardinality details reserved for logs/traces.

## Event Catalog

### `render.blank_frame_suspect`

Required fields:

- `backend` (`webgpu|gl|safe`)
- `aa_profile` (`msaa|post_aa|off`)
- `draw_calls` (number)
- `instance_count` (number)
- `frame_id` (number, log-only)
- `scene_generation` (number)

Alert guidance:

- page when `draw_calls == 0 && instance_count > 0`
- classify as critical when consecutive count > 3 frames

### `render.cache_stale_mismatch`

Required fields:

- `cache_key_hash` (log-only)
- `buffer_generation` (number)
- `bundle_generation` (number)
- `backend` (`webgpu|gl|safe`)

Alert guidance:

- page when stale mismatch repeats > 5 times in 60s

### `selection.no_hit`

Required fields:

- `reason_code` (`empty_pick|locked_layer|tolerance_small|not_selectable|unknown`)
- `modifier` (`replace|add|toggle`)
- `mode` (`pick|window|crossing|command`)
- `pick_tolerance_px` (number)

Alert guidance:

- warning when `reason_code=unknown` exceeds 1%

### `runtime.export_degraded`

Required fields:

- `missing_exports` (array, sampled)
- `pkg_version` (string)
- `fallback_mode` (`webgpu_primary|gl_fallback|safe_mode`)

Alert guidance:

- warning on any production occurrence

### `runtime.backend_fallback`

Required fields:

- `backend` (`webgpu|gl|safe`)
- `aa_profile` (`msaa|post_aa|off`)
- `fallback_reason` (`webgpu_available_but_no_adapter|device_lost|webgpu_unavailable|webgl_unavailable`)
- `adapter_status` (`webgpu_ready|webgpu_available_but_no_adapter|webgpu_unavailable|device_lost|unknown`)
- `at_ms` (number, log-only)

Alert guidance:

- warning when fallback reason repeats for the same scene/session
- page when fallback oscillates between profiles in one session

### `release.canary_blocked`

Required fields:

- `slo_name` (`black_frame_rate|command_failure_rate|recovery_latency_ms`)
- `current_value` (number)
- `budget_remaining` (number)
- `phase` (`canary|10|50|100`)

Alert guidance:

- create release-blocking incident automatically

### `sync.offline_queue_flushed`

Required fields:

- `doc_id_hash` (log-only)
- `queue_depth_before` (number)
- `flushed_ops` (number)
- `batch_bytes` (number)
- `flush_result` (`success|retry|drop`)
- `latency_ms` (number)

Alert guidance:

- warning when `flush_result=retry` repeats more than 3 times in 5 minutes
- page when `flush_result=drop` occurs in production

### `security.offline_license_blocked`

Required fields:

- `feature` (`edit_2d|export_2d|sync_delta|cloud_solver_3d`)
- `tier` (`online_full|offline_2d_edit|offline_readonly`)
- `license_state` (`valid|grace_period|expired|revoked|missing`)
- `reason_code` (`license_blocked|license_expired|offline_lease_stale|encrypted_store_required|readonly_tier_blocks_edit_or_export`)

Alert guidance:

- warning when `reason_code=license_blocked` appears for active paid tenants
- page when block ratio exceeds 5% after a rollout

## Cardinality Rules

- Metric tags must remain low cardinality.
- `frame_id`, `cache_key_hash`, `missing_exports`, and `at_ms` are log/trace fields only.
- Scene filename or tenant identifiers must not be metric tags.

## Minimum Retention

- Metrics: 30 days
- Logs/traces for incidents: 14 days

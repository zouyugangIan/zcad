# Selection User Manual (2026)

## Pick-first + Cycling

1. Click once on dense overlap area: system picks nearest candidate.
2. Press `Tab` repeatedly: cycle among overlap candidates.
3. Confirm by click/enter according command context.

## Window / Crossing

1. Drag left-to-right: `window` selection.
2. Drag right-to-left: `crossing` selection.
3. Modifier behavior:
   - `replace`: replace current selection
   - `add`: add into current selection
   - `toggle`: toggle membership

## No-hit Diagnostics

If click misses, UI should map `reason_code` to explainable message:

- `empty_pick`
- `locked_layer`
- `tolerance_small`
- `not_selectable`
- `unknown`

## Troubleshooting

1. If expected entity cannot be selected:
   - increase pick tolerance
   - unhide/unlock target layer
   - use window/crossing instead of single pick
2. If selection appears unstable in dense overlap:
   - use cycling (`Tab`)
   - run replay pack: `scripts/run_selection_stress_replay.sh`
3. If render anomalies appear after selection:
   - follow `docs/render_health_runbook_2026.md`

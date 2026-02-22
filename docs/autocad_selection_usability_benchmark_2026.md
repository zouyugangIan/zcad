# AutoCAD-grade Selection Usability Benchmark (2026)

## Target

This benchmark formalizes ADR-0005 `E7` for dense CAD selection:

- pick-first must hit expected target reliably in overlap-heavy drawings.
- `Tab` cycling must resolve overlaps without unstable jumps.
- no-hit diagnostics must be explainable and actionable.

## Baseline Artifact

- `docs/benchmarks/autocad_selection_usability_baseline_2026.json`

## Metrics

- `dense_pick_success_rate`
- `cycling_success_rate`
- `median_pick_latency_ms`
- `p95_pick_latency_ms`
- `average_steps_to_target`

## Validation

```bash
scripts/check_autocad_usability_benchmark.py \
  docs/benchmarks/autocad_selection_usability_baseline_2026.json
```

## GA Gate

Release can proceed only when all metrics satisfy threshold constraints in the same benchmark file.

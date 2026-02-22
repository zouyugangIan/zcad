# Error Budget Policy (2026)

## Scope

Applies to Cloud and Desktop releases sharing canonical frontend/runtime logic.

## SLOs

Primary SLOs:
- `black_frame_rate <= 0.2%`
- `command_failure_rate <= baseline + 1.0%`
- `recovery_latency_ms <= 120` (P95)
- `selection transaction replay consistency >= 99.995%`

Validation baseline:
- `50,000` interaction replay scenarios per candidate release.

## Error Budget

Budget period: 28 days.

Budget consumption examples:
- any unrecoverable blank frame: critical burn event
- repeated canary rollback due to same issue: major burn event

When budget is exhausted:
- **Freeze** all feature rollouts.
- Allow only reliability/security fixes.
- Require explicit incident review before unfreeze.

## Canary Policy

Stages:
1. `canary` (internal + synthetic)
2. `10%`
3. `50%`
4. `100%`

Promotion requires:
- no SLO violation in current stage window
- no unresolved critical incident
- parity and governance gates green

## Rollback Triggers

Immediate rollback if any one condition is met:
- `black_frame_rate > 0.2%`
- `command_failure_rate > baseline + 1.0%`
- `recovery_latency_ms` regression > 20% from baseline
- repeated `release.canary_blocked` in same stage

## Rollback Order

1. Disable `selectionWorker`
2. Disable `selectionOverlay`
3. Force GL safety profile
4. Roll back to previous stable release artifact

## Evidence Required for Release

- `scripts/check_error_budget_policy.py` passes
- parity report artifact present
- render/selection telemetry schema unchanged or documented
- runbook links updated

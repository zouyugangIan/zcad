# Selection Stress Replay (2026)

## Scope

This pack validates the high-risk path called out by ADR-0005:

- dense pick/box selection
- generation-safe preview updates
- no-hit clear policy
- repeated settle/idle transitions

## Assets

- Replay fixture: `apps/hycad-web-ui/tests/replay/selection_stress_replay_2026.json`
- Domain replay tests:
  - `apps/hycad-web-ui/src/cad-domain/selection/selectionConsistency.test.ts`
  - `apps/hycad-web-ui/src/cad-domain/selection/selectionReplay.test.ts`
  - `apps/hycad-web-ui/src/cad-domain/command/selectionBridge.test.ts`
- E2E fixture availability check:
  - `apps/hycad-web-ui/tests/e2e/selection-stress-replay.spec.ts`
- Runner:
  - `scripts/run_selection_stress_replay.sh`

## Run

```bash
scripts/run_selection_stress_replay.sh
```

## Pass Criteria

1. `selectionConsistency` random replay is deterministic across seeds.
2. Stress fixture replay ends with:
   - `phase=idle`
   - `previewIds=[]`
   - stable selected IDs.
3. Command bridge replay must route through canonical decoder and keep controller semantics stable.
4. E2E test confirms the fixture is packaged and the explicit render-diagnostics surface is reachable.

## Failure Handling

1. Capture failing seed or failing fixture step index from Vitest output.
2. Re-run only failing suite:
   - `bun run --cwd apps/hycad-web-ui test -- src/cad-domain/selection/selectionConsistency.test.ts`
3. Cross-check no-hit diagnostics mapping in:
   - `apps/hycad-web-ui/src/cad-domain/selection/noHitDiagnostics.ts`
4. Cross-check canonical decode schema in:
   - `apps/hycad-web-ui/src/cad-domain/wasm/bridge.ts`

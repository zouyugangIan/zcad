# ADR-0002: WASM API Versioning Contract

- Date: 2026-02-14
- Status: Accepted

## Context

Frontend and WASM core evolve independently; breaking API drift must be detectable.

## Decision

All critical `get_*` API responses include:

- `schema_version`
- `build_id`

Contract tests enforce field presence and required exports.

## Consequences

- Safer rollouts with explicit compatibility metadata.
- Allows two-version deprecation window strategy.

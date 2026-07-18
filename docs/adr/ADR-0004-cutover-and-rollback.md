# ADR-0004: Cutover and Rollback Strategy

- Date: 2026-02-14
- Status: Superseded by ADR-0008 (2026-07-18)

> The compatibility-entry rollback described below is historical. The complete
> command workspace is now the canonical UI and `/cloud-shell/` is retired.

## Context

Migration from compat-shell entrypoints to unified frontend requires reversible rollout.

## Decision

- Keep explicit cutover toggles in entrypoints.
- Preserve rollback route to compat-shell shell until GA criteria are met.
- Record milestone gate results in unified plan document.

## Consequences

- Faster incident response during migration.
- Clear governance for Beta/RC/GA decisions.

# ADR-0004: Cutover and Rollback Strategy

- Date: 2026-02-14
- Status: Accepted

## Context

Migration from legacy entrypoints to unified frontend requires reversible rollout.

## Decision

- Keep explicit cutover toggles in entrypoints.
- Preserve rollback route to legacy shell until GA criteria are met.
- Record milestone gate results in unified plan document.

## Consequences

- Faster incident response during migration.
- Clear governance for Beta/RC/GA decisions.

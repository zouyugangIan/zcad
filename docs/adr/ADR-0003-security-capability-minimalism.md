# ADR-0003: Least-Privilege Security Baseline

- Date: 2026-02-14
- Status: Accepted

## Context

Desktop shell introduces native file, dialog, and clipboard permissions.

## Decision

Use Tauri v2 capabilities with minimum required permissions only and enforce CSP/COOP/COEP/CORP at shell/dev-server boundaries.

## Consequences

- Reduced attack surface.
- Security review is check-list driven and auditable.

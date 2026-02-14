# ADR-0001: Unified Frontend with Next 16 + Tauri v2

- Date: 2026-02-14
- Status: Accepted

## Context

Need one frontend codebase across browser and desktop while preserving native capabilities.

## Decision

Adopt `apps/hycad-web-ui` as Next 16 app with static export for desktop packaging, and Tauri v2 shell in `apps/hycad-desktop-tauri`.

## Consequences

- Shared UI/domain code for web and desktop.
- Runtime-specific operations isolated in `CadRuntime` adapter.
- Desktop build requires static export constraints.

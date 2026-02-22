# Font Bundle Placeholder

This directory is reserved for deterministic cross-platform font bundles.

Recommended package set for 2026 baseline:

- `Noto Sans CJK SC` (UI + CJK)
- `Noto Sans Symbols 2` (CAD symbols)
- Optional mono fallback for command panel

For repository size control, binary fonts are managed via release artifacts and copied into this folder during packaging.

Policy:

- Do not rely on `fonts.googleapis.com` in production entries.
- Keep CSP compatible with `style-src 'self'` and `style-src-elem 'self'`.
- If online font loading is needed for diagnostics, use dedicated non-production pages only.

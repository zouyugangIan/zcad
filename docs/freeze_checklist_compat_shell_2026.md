# Compatibility Shell Freeze Checklist (UF-QA-T07)

- Date: 2026-02-14
- Scope: `hycad-app-cloud/index.html`

## Rules

- Only allow fixes for security, crash, and data-loss.
- Feature additions must target unified frontend only.
- Any compatibility-shell patch requires linked incident ticket and rollback note.

## Verification

- [ ] Weekly PR review confirms no feature PR merged into compatibility-shell paths.
- [ ] Security fixes are mirrored into unified path when applicable.
- [ ] Freeze status reflected in release milestones.

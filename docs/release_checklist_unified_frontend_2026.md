# Unified Frontend 2026 Release Checklist

## REL-T03 Release Artifacts

- [ ] `apps/hycad-web-ui/out` built from clean checkout
- [ ] `apps/hycad-desktop-tauri` desktop bundles generated
- [ ] Artifacts include `build_id` and `schema_version`
- [ ] SHA256 checksums generated
- [ ] Signature completed (team key)

## REL-T04 Diagnostics

- [ ] Diagnostic export produces JSON package
- [ ] Package includes runtime, logs, render stats, build metadata
- [ ] Support can reproduce issue with diagnostic package only

## QA Gates

- [ ] QA-T01 e2e passed
- [ ] QA-T02 visual baseline updated and approved
- [ ] QA-T03 parity check passed
- [ ] QA-T05 RC checklist passed
- [ ] QA-T06 GA checklist passed

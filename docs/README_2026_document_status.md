# Docs Status Index (2026-02-20)

本文件用于记录 `docs/` 文档清理后的主文档分工，避免重复维护。

## Canonical Docs

- `docs/adr/ADR-0006-font-rendering-architecture-202607.md`
  - 作用：UI 与 CAD 图纸文字的字体来源、缩放不变量、缓存和扩展机制。

- `docs/half_implemented_features_master_plan_2026.md`
  - 作用：跨模块半实现能力的统一治理与任务分解（主执行面）。
- `docs/unified_frontend_architecture_2026.md`
  - 作用：统一前端路线与跨端执行计划（Web + Desktop）。
- `docs/completed_capability_baselines_2026.md`
  - 作用：序列化/文本/WASM 已完成能力的统一基线（由已完成文档合并而来）。
- `docs/cloud_offline_upgrade_requirements_2026.md`
  - 作用：云端主权威 + 离线 2D + 安全同步升级需求与 jobs 执行闭环。
- `docs/cloud_cad_million_primitives_bevy_ecs_upgrade_plan_2026.md`
  - 作用：云 CAD 百万图元、加载/上传/可见性改造、`bevy_ecs` 受控引入以及公网部署要求的双语执行主文档。

## Operational Checklists / Runbooks

- `docs/release_checklist_unified_frontend_2026.md`
- `docs/freeze_checklist_compat_shell_2026.md`
- `docs/render_health_runbook_2026.md`
- `docs/box_selection_button_qa_2026.md`

## Archives

- `docs/archive_compat_shell_design_and_migration_notes_2026.md`
  - 作用：归档历史设计/迁移文档的有效结论，避免根目录遗留过期说明文档。

## Cleanup Actions Applied

以下文档已被主文档覆盖并删除：

- `docs/DWG_SUPPORT_PLAN.md`
- `docs/command_implementation_plan.md`
- `docs/code_review_selection_font_2026.md`
- `docs/msdf_evaluation_2026.md`
- `docs/text_glyph_and_perf_hud_2026.md`
- `docs/text_stack_upgrade_window_2026.md`
- `docs/serialization_jobs_execution_2026.md`
- `docs/rkyv_zero_copy_design.md`
- `docs/serialization_architecture_2026.md`
- `docs/text_system_master_plan_2026.md`
- `docs/wasm_performance_diagnosis.md`
- `Zcad_design1.md`
- `Zcad_design2.md`
- `DEV_SERVER_MIGRATION.md`
- `docs/rkyv_architecture.png`
- `docs/selection.png`

说明：若需历史细节，请从 Git 历史检索对应文件。

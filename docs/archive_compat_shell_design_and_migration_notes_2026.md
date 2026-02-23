# Historical Design/Migration Archive (2026-02-20)

> 状态：Archive（历史资料已收口，不再作为执行依据）

## 1. 合并来源（已删除）

- `Zcad_design1.md`
- `Zcad_design2.md`
- `DEV_SERVER_MIGRATION.md`

## 2. 保留的有效结论

### 2.1 架构方向

- 保留“统一前端 + 跨端复用”的主方向。
- 现行执行文档以 `docs/unified_frontend_architecture_2026.md` 为准。

### 2.2 模块化原则

- 核心能力按 workspace crate 拆分并独立测试。
- 公共数据结构集中管理，避免跨模块重复定义。

### 2.3 dev-server 跨平台结论

- 跨平台兼容方案已稳定，启动与验证流程以 `README.md` 和 `start-dev-server.sh` / `start-dev-server.ps1` 为准。
- 历史迁移过程不再单独维护，改由当前脚本与主文档直接覆盖。

## 3. 现行入口（替代关系）

- 架构/任务主文档：`docs/unified_frontend_architecture_2026.md`
- 研发主任务面：`docs/half_implemented_features_master_plan_2026.md`
- 完成能力基线：`docs/completed_capability_baselines_2026.md`

## 4. 规则

- 新需求禁止写入历史归档文档。
- 如需追溯历史细节，统一通过 Git 历史查看原文件版本。

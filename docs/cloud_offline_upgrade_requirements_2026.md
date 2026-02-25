# Cloud CAD 离线 2D 与安全同步升级需求文档（2026）

- 状态：Active (Jobs Completed)
- 版本：1.0
- 日期：2026-02-25
- 适用范围：`apps/hycad-web-ui`（canonical frontend）与其治理文档

## 1. 目标与评分标准

本升级文档用于落地 Figma 风格的“云端主权威 + 受限离线 + 可恢复同步”策略，并约束 2026 年可持续维护成本。

质量评分（100 分）：

1. 架构清晰度（20 分）
2. 离线能力边界可执行性（20 分）
3. 安全与许可证门禁（20 分）
4. 同步确定性与可恢复性（20 分）
5. 测试与文档可追溯性（20 分）

验收目标：总分 >= 90。

## 2. 产品与技术范围

产品范围：

1. 离线可用能力限定为 2D 浏览/编辑/导出子集。
2. 云端专属能力（如 3D 求解）必须在线。
3. 离线期间保留本地操作日志，联网后执行增量同步。

非目标：

1. 不在本次升级中实现冲突自动合并引擎。
2. 不在本次升级中重写渲染后端（Vulkan/Metal 仍由后续性能决策驱动）。
3. 不在兼容壳层 `hycad-app-cloud/index.html` 新增业务状态机。

## 3. 2026 最佳实践约束

1. 单一主干：业务域逻辑仅在 `apps/hycad-web-ui/src/cad-domain`。
2. 离线授权默认收敛：许可证无效或租约过期时，自动降级到只读。
3. 确定性批处理：离线日志按本地序号严格有序，批量上传可重试。
4. 可观测优先：对“离线队列刷写”和“离线许可证拦截”增加标准事件。
5. 文档与代码同变更：修改主干逻辑必须更新架构文档。

## 4. 需求明细

### 4.1 功能需求

1. 需要可计算离线能力等级：`online_full | offline_2d_edit | offline_readonly`。
2. 需要按 feature 门禁：`view_2d | edit_2d | export_2d | sync_delta | cloud_solver_3d`。
3. 需要离线日志队列支持：
   - 去重（按 `opId`）
   - 顺序号（`localSeq`）
   - 容量预算（条数与字节）
   - 批量同步（`maxEntries/maxBytes`）
   - ACK 后剔除

### 4.2 安全需求

1. 离线编辑必须满足：
   - 许可证可用（`valid` 或 `grace_period`）
   - 离线租约未过期
   - 本地加密存储可用
2. 许可证 `revoked/missing/expired` 必须触发可解释拦截原因码。
3. 云端能力 `cloud_solver_3d` 必须在 `online_full` 才能执行。

### 4.3 可观测性需求

1. 新增 `sync.offline_queue_flushed` 事件契约。
2. 新增 `security.offline_license_blocked` 事件契约。
3. 原有 `runtime.backend_fallback` / `runtime.export_degraded` 不回退。

### 4.4 测试需求

1. 离线策略需覆盖：在线、离线可编辑、租约过期、加密缺失、许可证撤销。
2. 日志队列需覆盖：顺序号、去重、预算限制、批处理、ACK、统计。
3. 所有新增测试必须进入 `cad-domain` 主干测试集合。

## 5. Jobs（执行版）

| Job ID | 类型 | 目标 | 输出文件 | 验收 |
| --- | --- | --- | --- | --- |
| JOB-OFFLINE-01 | Code | 实现离线策略模型与能力分级 | `apps/hycad-web-ui/src/cad-domain/offline/offlinePolicy.ts` | 单测通过 |
| JOB-OFFLINE-02 | Code | 实现按 feature 的离线安全门禁 | `apps/hycad-web-ui/src/cad-domain/offline/offlinePolicy.ts` | 单测通过 |
| JOB-OFFLINE-03 | Code | 实现操作日志队列与顺序号/去重/预算控制 | `apps/hycad-web-ui/src/cad-domain/offline/operationJournal.ts` | 单测通过 |
| JOB-OFFLINE-04 | Code | 实现同步 batch 生成与 ACK 剔除 | `apps/hycad-web-ui/src/cad-domain/offline/operationJournal.ts` | 单测通过 |
| JOB-OFFLINE-05 | Test | 补齐离线策略测试覆盖 | `apps/hycad-web-ui/src/cad-domain/offline/offlinePolicy.test.ts` | `vitest` 通过 |
| JOB-OFFLINE-06 | Test | 补齐日志队列测试覆盖 | `apps/hycad-web-ui/src/cad-domain/offline/operationJournal.test.ts` | `vitest` 通过 |
| JOB-OFFLINE-07 | Docs | 更新统一前端架构文档契约 | `docs/unified_frontend_architecture_2026.md` | 文档包含 offline 模块契约 |
| JOB-OFFLINE-08 | Docs | 更新遥测事件契约 | `docs/telemetry/render_selection_events_2026.md` | 文档包含新增事件定义 |
| JOB-OFFLINE-09 | Docs | 将本升级文档登记进 2026 文档索引 | `docs/README_2026_document_status.md` | 索引可见 |

## 6. Job 完成快照

- [x] JOB-OFFLINE-01 实现离线策略模型与能力分级
- [x] JOB-OFFLINE-02 实现按 feature 的离线安全门禁
- [x] JOB-OFFLINE-03 实现操作日志队列与顺序号/去重/预算控制
- [x] JOB-OFFLINE-04 实现同步 batch 生成与 ACK 剔除
- [x] JOB-OFFLINE-05 补齐离线策略测试覆盖
- [x] JOB-OFFLINE-06 补齐日志队列测试覆盖
- [x] JOB-OFFLINE-07 更新统一前端架构文档契约
- [x] JOB-OFFLINE-08 更新遥测事件契约
- [x] JOB-OFFLINE-09 将本升级文档登记进 2026 文档索引

## 7. 验收命令

```bash
npm --prefix apps/hycad-web-ui run test -- src/cad-domain/offline/offlinePolicy.test.ts src/cad-domain/offline/operationJournal.test.ts src/cad-domain/capability/parallelMode.test.ts
```

## 8. 风险与后续建议

当前交付已完成离线策略与日志同步“前端域层闭环”，仍需后端配合项：

1. 服务端按 `localSeq/opId` 提供幂等写入与 ACK 回执。
2. 服务端冲突分类（几何/约束/属性）策略落地。
3. 企业许可证刷新通道需提供稳定租约时间源。

以上后端项不阻塞本次 jobs 的完成认定，但会决定下一阶段的生产可用度上限。

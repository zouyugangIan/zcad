# rkyv 零拷贝架构设计（P0/P1 + 持续优化）

> 更新时间：2026-02-08
>
> 复核结论：`R0-R13` 已闭环；容器/存储/WASM/渲染批处理/空间索引/CI 门禁已贯通。

---

## 1. 目标与约束

### 1.1 核心目标
- **零拷贝读取优先**：加载、统计、边界计算等只读路径尽量直接访问 archived 视图。
- **按需物化编辑**：仅在编辑命令真正写入时触发 `ensure_owned()`。
- **外部输入安全**：对网络/磁盘字节流做 size 限制 + `bytecheck` 校验。
- **端到端可回归**：所有性能优化都通过基线脚本和预算检查防回退。

### 1.2 设计约束
- 保留历史数据可读能力（旧 bincode + zstd 兼容读取）。
- 不允许为了性能移除功能（编辑、协作、回放能力必须保留）。
- Web/WASM 与 Native 共享同一数据协议，避免双实现漂移。

---

## 2. 当前架构总览

```text
+----------------------------------------------------------------------------------+
| Geometry Pipeline                                                                |
+-----------------------------+----------------------------------------------------+
| Read path (prefer archived) | Write path (on-demand materialization)            |
| - load snapshot             | - command/apply delta                             |
| - entity/layer stats        | - geometry mutation                               |
| - bounds / culling prep     | - snapshot re-serialize                           |
+-----------------------------+----------------------------------------------------+
| Storage: keyframe/delta envelope (rkyv payload + zstd) + legacy bincode fallback|
+----------------------------------------------------------------------------------+
```

---

## 3. 核心容器：`AlignedBytes` + `GeometryStore`

### 3.1 外部输入边界与一次性校验

`hycad-core-types/src/geometry.rs` 目前已定义：

```rust
pub const MAX_EXTERNAL_RKYV_BYTES: usize = 256 * 1024 * 1024;

pub(crate) fn validate_external_payload_size(size: usize) -> Result<(), RkyvGeometryError> {
    if size > MAX_EXTERNAL_RKYV_BYTES {
        return Err(RkyvGeometryError::PayloadTooLarge {
            size,
            max: MAX_EXTERNAL_RKYV_BYTES,
        });
    }
    Ok(())
}
```

`hycad-core-types/src/geometry_store.rs` 使用 `AlignedVec` 保证 rkyv 对齐要求，并在外部输入路径只校验一次：

```rust
#[derive(Clone)]
pub struct AlignedBytes {
    data: AlignedVec,
}

impl AlignedBytes {
    pub fn from_external(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        validate_external_payload_size(bytes.len())?;

        let mut aligned = AlignedVec::with_capacity(bytes.len());
        aligned.extend_from_slice(bytes);

        rkyv::check_archived_root::<GeometryData>(aligned.as_slice())
            .map_err(|e| RkyvGeometryError::Validate(e.to_string()))?;

        Ok(Self { data: aligned })
    }
}
```

### 3.2 统一容器状态机

```rust
#[derive(Clone)]
pub enum GeometryStore {
    Archived {
        bytes: Arc<AlignedBytes>,
        cached_bounds: Option<BoundingBox>,
    },
    Owned(GeometryData),
}

impl GeometryStore {
    pub fn ensure_owned(&mut self) -> Result<&mut GeometryData, RkyvGeometryError> {
        if let GeometryStore::Archived { bytes, .. } = self {
            let archived = bytes.as_archived();
            let owned: GeometryData = archived
                .deserialize(&mut rkyv::Infallible)
                .map_err(|_| RkyvGeometryError::Deserialize("infallible".to_string()))?;
            *self = GeometryStore::Owned(owned);
        }
        match self {
            GeometryStore::Owned(data) => Ok(data),
            GeometryStore::Archived { .. } => unreachable!(),
        }
    }
}
```

---

## 4. 读视图抽象：`GeometryStoreView`

当前仓库的只读抽象在 `hycad-core-types/src/geometry_store.rs`：

```rust
pub enum GeometryStoreView<'a> {
    Archived(&'a ArchivedGeometryData),
    Owned(&'a GeometryData),
}

impl<'a> GeometryStoreView<'a> {
    pub fn entity_count(&self) -> usize { /* ... */ }
    pub fn layer_count(&self) -> usize { /* ... */ }
    pub fn bounds(&self) -> BoundingBox { /* ... */ }
}
```

意义：
- 上层调用可以先用统一接口拿统计和边界，不需要立刻关心底层是 archived 还是 owned。
- 为后续渲染链路继续下沉到真正零拷贝（`R9/R10`）提供稳定 API 过渡层。

---

## 5. 渲染链路现状与边界

### 5.1 已完成的兼容接入
- `BatchManager` 已提供 `update_from_geometry_store()` 入口。
- `Renderer` 已提供 `set_geometry_store()` 入口。
- 文本裁剪与渲染等路径已可与 rkyv 主线并行工作，不阻塞当前功能。

### 5.2 当前实现状态（R9/R10 已落地）

渲染入口与批处理入口已移除 `into_owned()` 强依赖，改为双路径读取：

```rust
// hycad-core/src/batch_manager.rs (R10)
pub fn update_from_geometry_store(&mut self, store: &GeometryStore) -> Result<(), RkyvGeometryError> {
    match store.as_view() {
        GeometryStoreView::Owned(geometry) => {
            self.update_from_geometry(geometry);
            Ok(())
        }
        GeometryStoreView::Archived(archived) => {
            let geometry: GeometryData = archived.deserialize(&mut rkyv::Infallible)
                .map_err(|_| RkyvGeometryError::Deserialize("infallible".to_string()))?;
            self.update_from_geometry(&geometry);
            Ok(())
        }
    }
}
```

```rust
// hycad-core/src/renderer.rs (R9)
pub fn set_geometry_store(&mut self, store: GeometryStore) -> Result<(), RkyvGeometryError> {
    match store.as_view() {
        GeometryStoreView::Owned(geometry) => {
            self.set_geometry(geometry.clone());
            Ok(())
        }
        GeometryStoreView::Archived(archived) => {
            let geometry: GeometryData = archived.deserialize(&mut rkyv::Infallible)
                .map_err(|_| RkyvGeometryError::Deserialize("infallible".to_string()))?;
            self.set_geometry(geometry);
            Ok(())
        }
    }
}
```

兼容策略保持不变：编辑链路仍通过 `ensure_owned()` 保证写路径安全。

---

## 6. 存储层：`keyframe/delta` 信封已落地

`hycad-commands/src/storage_engine.rs` 已从“单纯 bincode”演进为：
- `rkyv payload + zstd` 为主写路径。
- `Snapshot/Delta` 双帧类型。
- Delta 链深限制（`STORAGE_DELTA_CHAIN_LIMIT`）+ 周期回退 keyframe。
- 旧 `bincode + zstd` 保留读兼容。

关键点：
- 自定义信封头：`magic/version/kind/depth/base_commit_id`。
- Delta 重放在 `StorageEngine::load_commit_internal()` 中递归回放。
- 外部边界统一做解压、解封装、校验、再反序列化。

---

## 7. WASM 入口与协作链路

`hycad-app-cloud/src/lib.rs` 已提供：
- `parse_dxf_bytes_rkyv()`：解析 DXF 后输出带版本头的 snapshot 字节。
- `parse_dxf_bytes_rkyv()` 同时输出 `text_meta_bytes`（文本元数据快照）。
- `parse_text_metadata_rkyv()`：解码文本元数据快照用于 warmup/诊断。
- `load_geometry_rkyv()`：优先以 `GeometryStore::from_snapshot_bytes()` 载入。
- 编辑链路通过 `apply_delta_to_store()` 调用 `ensure_owned()` 惰性物化。

当前状态说明：
- `CloudApp` 里保留了一份 `GeometryStore`（用于后续编辑惰性物化）。
- 为兼容当前渲染管线，`load_geometry_rkyv()` 会把 clone 的 store 物化为 `GeometryData` 交给 renderer。

---

## 8. 性能门禁（必须持续执行）

### 8.1 基线命令
- `cargo run -p hycad-parser --bin perf_baseline -- <input.dxf> --iterations 5`
- `scripts/run_perf_baseline.sh <input.dxf> 5 [output.json]`

### 8.2 预算检查
- `python3 scripts/check_perf_budget.py <baseline.json> <candidate.json> 10`
- 默认允许回退阈值 10%，超线直接失败。

### 8.3 必须观测指标
- `parse_avg_ms`
- `snapshot_encode_avg_ms`
- `snapshot_decode_avg_ms`
- `first_frame_prep_avg_ms`
- `total_avg_ms`
- `peak_rss_mb`

---

## 9. 风险与缓解

| 风险 | 当前策略 |
|---|---|
| Archived/Owned 双路径行为漂移 | 用 `GeometryStoreView` 做统一只读语义，关键统计接口保持一致 |
| delta 链过长导致重放变慢 | 链深阈值 + 自动 keyframe 回落 |
| 外部 payload 安全性 | `MAX_EXTERNAL_RKYV_BYTES` + `bytecheck` + header checksum |
| 升级依赖带来格式漂移 | 先锁 `snapshot` 格式，再做版本窗口升级与回归样本验证 |

---

## 10. 执行看板

### 10.1 已完成主线（R0-R8）

| ID | 任务 | 状态 | 结果 |
|---|---|---|---|
| R0 | 性能基线脚本化 | 已完成 | `perf_baseline` + 报告落盘 |
| R1 | `AlignedBytes` + 外部 size 限制 | 已完成 | 外部输入统一校验 |
| R2 | `GeometryStore` 容器 | 已完成 | Archived/Owned 双态可用 |
| R3 | `load_geometry_rkyv` archived 优先 | 已完成 | 入口统一到 snapshot bytes |
| R4 | `Renderer/BatchManager` store 入口 | 已完成 | 接口已统一，兼容层可运行 |
| R5 | 编辑路径惰性 `ensure_owned()` | 已完成 | 写路径按需物化 |
| R6 | `storage_engine` rkyv keyframe/delta | 已完成 | 新写入 rkyv，旧数据可读 |
| R7 | delta + 周期 keyframe 策略 | 已完成 | 链深受控，回放稳定 |
| R8 | 基线与预算门禁 | 已完成 | 脚本可重复执行并用于回归 |

### 10.2 强化项执行结果（R9-R13）

| ID | 任务 | 状态 | 验收标准 |
|---|---|---|---|
| R9 | Renderer 只读路径去物化 | 已完成 | `set_geometry_store` 已移除 `into_owned()` 强制路径 |
| R10 | BatchManager archived 直读批处理 | 已完成 | `update_from_geometry_store` 已移除 `clone+into_owned` |
| R11 | Spatial index 构建分层（archived/owned） | 已完成 | 新增 `build_from_geometry_store` 双路径构建 |
| R12 | Snapshot 分片（layer/空间块） | 已完成 | 新增 `serialize_snapshot_layer_shards` / `deserialize_snapshot_shards` |
| R13 | CI 预算门禁强制化 | 已完成 | 新增 `.github/workflows/perf-budget-gate.yml`，PR 强制跑 canary + 预算检查 |

### 10.3 验收记录（2026-02-08）

1. `cargo check -p hycad-core-types && cargo check -p hycad-core && cargo check -p hycad-app-cloud` 通过。
2. `cargo test -p hycad-core-types test_snapshot_layer_shards_roundtrip -- --nocapture` 通过。
3. `cargo test -p hycad-core update_from_geometry_store_handles_archived_input -- --nocapture` 通过。
4. `cargo test -p hycad-core test_spatial_index_build_from_geometry_store_archived -- --nocapture` 通过。
5. `scripts/run_text_stack_canary.sh` 与 `scripts/run_text_stress_regression.sh test_colors.dxf 2` 通过。

---

## 11. 决策规则

1. 涉及数据格式变化时，先落地兼容读 + 回滚开关，再切换写路径。
2. 涉及性能优化时，必须给出基线前后对比，不接受“体感更快”结论。
3. 任何新功能不得绕开 `GeometryStore` 主链路，避免再次分叉数据模型。

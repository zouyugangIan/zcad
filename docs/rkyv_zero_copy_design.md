# rkyv 零拷贝架构设计（P0/P1）

> **目标**：最大化 rkyv 收益，实现真正的零拷贝访问，降低大图纸加载/渲染的 CPU 开销和内存峰值。

> IDE 显示建议：请使用 UTF-8 编码；若代码块中的中文注释显示为方块，请为等宽字体配置 CJK 回退字体（如 JetBrains Mono + Noto Sans Mono CJK）。

> 复核状态（2026-02）：当前仓库已具备 `serialize_snapshot/deserialize_snapshot` 与 header 校验基础，
> 但渲染加载路径仍以 `GeometryData` owned 反序列化为主；`GeometryStore` / archived 只读渲染链路尚未落地。

---

## 一、核心设计：GeometryStore 容器

### 1.1 设计理念

```
+---------------------------------------------------------------+
| GeometryStore                                                 |
+---------------------------+-----------------------------------+
| Archived mode (zero-copy) | Owned mode (editable)            |
| - render traversal        | - entity add/remove/update       |
| - index build             | - editing commands               |
| - bounds calc             | - serialize to storage           |
| memory overhead: ~0       | memory overhead: full structures |
+---------------------------+-----------------------------------+
| Transition: Archived -> Owned (on-demand, when editing)      |
+---------------------------------------------------------------+
```

### 1.2 核心类型定义

```rust
// hycad-core-types/src/geometry_store.rs

use rkyv::check_archived_root;
use rkyv::util::{archived_root, AlignedVec};
use std::sync::Arc;

/// rkyv-aligned byte buffer for zero-copy access.
pub struct AlignedBytes {
    /// Aligned byte storage (rkyv requires 16-byte alignment).
    data: AlignedVec,
}

const MAX_EXTERNAL_BYTES: usize = 256 * 1024 * 1024; // 256 MiB, tune for business limits.

impl AlignedBytes {
    /// Build from external input (network/disk) with one-time validation.
    pub fn from_external(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        if bytes.len() > MAX_EXTERNAL_BYTES {
            return Err(RkyvGeometryError::Validate("payload too large".to_string()));
        }

        let mut aligned = AlignedVec::with_capacity(bytes.len());
        aligned.extend_from_slice(bytes);
        
        // External input: enforce bytecheck exactly once.
        check_archived_root::<GeometryData>(&aligned)
            .map_err(|e| RkyvGeometryError::Validate(e.to_string()))?;
        
        Ok(Self { data: aligned })
    }
    
    /// Build from internal serialization (trusted, skip re-validation).
    pub fn from_internal(aligned: AlignedVec) -> Self {
        Self { data: aligned }
    }
    
    /// Get archived view with zero additional cost.
    #[inline]
    pub fn as_archived(&self) -> &ArchivedGeometryData {
        // SAFETY: validated at construction time or sourced internally.
        unsafe { archived_root::<GeometryData>(&self.data) }
    }
    
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Unified geometry container: zero-copy read + on-demand editing.
pub enum GeometryStore {
    /// Archived mode: read directly from rkyv view, no extra allocation.
    Archived {
        /// Aligned bytes from network/disk/cache.
        bytes: Arc<AlignedBytes>,
        /// Cached bounds to avoid repeated recomputation.
        cached_bounds: Option<BoundingBox>,
    },
    
    /// Owned mode: full Rust structure for mutable operations.
    Owned(GeometryData),
}

impl GeometryStore {
    /// Build from external bytes (network/disk input).
    pub fn from_external_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let aligned = AlignedBytes::from_external(bytes)?;
        Ok(Self::Archived {
            bytes: Arc::new(aligned),
            cached_bounds: None,
        })
    }
    
    /// Build from existing owned GeometryData.
    pub fn from_owned(data: GeometryData) -> Self {
        Self::Owned(data)
    }
    
    /// Ensure mutable access (lazy materialization).
    pub fn ensure_owned(&mut self) -> &mut GeometryData {
        if let GeometryStore::Archived { bytes, .. } = self {
            // Deserialize only when mutation is required.
            let archived = bytes.as_archived();
            let owned: GeometryData = archived
                .deserialize(&mut rkyv::Infallible)
                .expect("infallible deserialize");
            *self = GeometryStore::Owned(owned);
        }
        
        match self {
            GeometryStore::Owned(data) => data,
            _ => unreachable!(),
        }
    }
    
    /// Get read-only view (for rendering/index build).
    pub fn as_geometry_view(&self) -> GeometryView<'_> {
        match self {
            GeometryStore::Archived { bytes, .. } => {
                GeometryView::Archived(bytes.as_archived())
            }
            GeometryStore::Owned(data) => {
                GeometryView::Owned(data)
            }
        }
    }
    
    /// Serialize to rkyv bytes (for storage/network transport).
    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        match self {
            GeometryStore::Archived { bytes, .. } => {
                // Already in rkyv format, return directly.
                Ok(bytes.as_bytes().to_vec())
            }
            GeometryStore::Owned(data) => {
                data.to_rkyv_bytes()
            }
        }
    }
}
```

---

## 二、GeometryRead Trait：统一访问抽象

### 2.1 Trait 定义

```rust
// hycad-core-types/src/geometry_read.rs

use crate::{Entity, ArchivedEntity, BoundingBox, EntityId, Layer};

/// NOTE: See surrounding markdown for full description.
/// 
/// NOTE: See surrounding markdown for full description.
/// NOTE: See surrounding markdown for full description.
pub trait GeometryRead {
    /// NOTE: See surrounding markdown for full description.
    type Entity<'a> where Self: 'a;
    
    /// NOTE: See surrounding markdown for full description.
    type Layer<'a> where Self: 'a;
    
    /// NOTE: See surrounding markdown for full description.
    fn entities(&self) -> impl Iterator<Item = Self::Entity<'_>>;
    
    /// NOTE: See surrounding markdown for full description.
    fn entity_count(&self) -> usize;
    
    /// NOTE: See surrounding markdown for full description.
    fn layers(&self) -> impl Iterator<Item = Self::Layer<'_>>;
    
    /// NOTE: See surrounding markdown for full description.
    fn bounds(&self) -> BoundingBox;
    
    /// NOTE: See surrounding markdown for full description.
    fn find_entity(&self, id: EntityId) -> Option<Self::Entity<'_>>;
}

/// NOTE: See surrounding markdown for full description.
impl GeometryRead for GeometryData {
    type Entity<'a> = &'a Entity;
    type Layer<'a> = &'a Layer;
    
    fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.entities.iter()
    }
    
    fn entity_count(&self) -> usize {
        self.entities.len()
    }
    
    fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.values()
    }
    
    fn bounds(&self) -> BoundingBox {
        self.bounds.clone()
    }
    
    fn find_entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id() == id)
    }
}

/// NOTE: See surrounding markdown for full description.
impl GeometryRead for ArchivedGeometryData {
    type Entity<'a> = &'a ArchivedEntity;
    type Layer<'a> = &'a ArchivedLayer;
    
    fn entities(&self) -> impl Iterator<Item = &ArchivedEntity> {
        self.entities.iter()
    }
    
    fn entity_count(&self) -> usize {
        self.entities.len()
    }
    
    fn layers(&self) -> impl Iterator<Item = &ArchivedLayer> {
        self.layers.values()
    }
    
    fn bounds(&self) -> BoundingBox {
        // NOTE: See surrounding markdown for full details.
        BoundingBox {
            min: Point2D::new(self.bounds.min.x.into(), self.bounds.min.y.into()),
            max: Point2D::new(self.bounds.max.x.into(), self.bounds.max.y.into()),
        }
    }
    
    fn find_entity(&self, id: EntityId) -> Option<&ArchivedEntity> {
        self.entities.iter().find(|e| e.id() == id)
    }
}
```

### 2.2 视图包装（简化使用）

```rust
/// NOTE: See surrounding markdown for full description.
pub enum GeometryView<'a> {
    Archived(&'a ArchivedGeometryData),
    Owned(&'a GeometryData),
}

impl<'a> GeometryView<'a> {
    /// NOTE: See surrounding markdown for full description.
    pub fn for_each_entity<F>(&self, mut f: F)
    where
        F: FnMut(EntityRef<'_>),
    {
        match self {
            GeometryView::Archived(data) => {
                for entity in data.entities.iter() {
                    f(EntityRef::Archived(entity));
                }
            }
            GeometryView::Owned(data) => {
                for entity in data.entities.iter() {
                    f(EntityRef::Owned(entity));
                }
            }
        }
    }
    
    pub fn entity_count(&self) -> usize {
        match self {
            GeometryView::Archived(data) => data.entities.len(),
            GeometryView::Owned(data) => data.entities.len(),
        }
    }
    
    pub fn bounds(&self) -> BoundingBox {
        match self {
            GeometryView::Archived(data) => data.bounds(),
            GeometryView::Owned(data) => data.bounds.clone(),
        }
    }
}

/// NOTE: See surrounding markdown for full description.
pub enum EntityRef<'a> {
    Archived(&'a ArchivedEntity),
    Owned(&'a Entity),
}

impl<'a> EntityRef<'a> {
    pub fn id(&self) -> EntityId {
        match self {
            EntityRef::Archived(e) => e.id(),
            EntityRef::Owned(e) => e.id(),
        }
    }
    
    pub fn layer(&self) -> &str {
        match self {
            EntityRef::Archived(e) => e.layer(),
            EntityRef::Owned(e) => e.layer(),
        }
    }
    
    /// NOTE: See surrounding markdown for full description.
    pub fn as_line(&self) -> Option<LineData> {
        match self {
            EntityRef::Archived(e) => e.as_line(),
            EntityRef::Owned(e) => e.as_line(),
        }
    }
    
    /// NOTE: See surrounding markdown for full description.
    pub fn as_circle(&self) -> Option<CircleData> {
        match self {
            EntityRef::Archived(e) => e.as_circle(),
            EntityRef::Owned(e) => e.as_circle(),
        }
    }
    
    // NOTE: See surrounding markdown for full details.
}

/// NOTE: See surrounding markdown for full description.
#[derive(Clone, Copy)]
pub struct LineData {
    pub start_x: f64,
    pub start_y: f64,
    pub end_x: f64,
    pub end_y: f64,
    pub color: u32,
    pub line_width: f32,
}
```

---

## 三、改造点：BatchManager 和 Renderer

### 3.1 BatchManager 改造

```rust
// hycad-core/src/batch_manager.rs

impl BatchManager {
    /// NOTE: See surrounding markdown for full description.
    // pub fn update_from_geometry(&mut self, geometry: &GeometryData) { ... }
    
    /// NOTE: See surrounding markdown for full description.
    pub fn update_from_geometry_view(&mut self, view: GeometryView<'_>) {
        self.clear();
        
        view.for_each_entity(|entity_ref| {
            match entity_ref {
                EntityRef::Archived(e) | EntityRef::Owned(e) => {
                    // NOTE: See surrounding markdown for full details.
                    if let Some(line) = entity_ref.as_line() {
                        self.add_line_instance(line);
                    }
                    if let Some(circle) = entity_ref.as_circle() {
                        self.add_circle_instance(circle);
                    }
                    // ...
                }
            }
        });
    }
}
```

### 3.2 Renderer 改造

```rust
// hycad-core/src/renderer.rs

impl Renderer {
    /// NOTE: See surrounding markdown for full description.
    pub fn set_geometry(&mut self, store: GeometryStore) {
        self.geometry_store = store;
        self.needs_buffer_update = true;
    }
    
    pub fn update_buffers(&mut self) {
        let view = self.geometry_store.as_geometry_view();
        self.batch_manager.update_from_geometry_view(view);
        // NOTE: See surrounding markdown for full details.
    }
}
```

---

## 四、存储层改造（P0）

### 4.1 storage_engine.rs 改造

```rust
// hycad-commands/src/storage_engine.rs

impl CompressedStorage {
    /// NOTE: See surrounding markdown for full description.
    pub fn compress_scene(scene: &SceneSnapshot) -> Result<Vec<u8>, StorageError> {
        // NOTE: See surrounding markdown for full details.
        let rkyv_bytes = scene.geometry.serialize_snapshot()
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        
        // NOTE: See surrounding markdown for full details.
        if rkyv_bytes.len() > COMPRESSION_THRESHOLD {
            zstd::encode_all(&rkyv_bytes[..], 3)
                .map_err(|e| StorageError::CompressionError(e.to_string()))
        } else {
            Ok(rkyv_bytes)
        }
    }
    
    pub fn decompress_scene(data: &[u8]) -> Result<GeometryStore, StorageError> {
        // NOTE: See surrounding markdown for full details.
        let bytes = if is_zstd_compressed(data) {
            zstd::decode_all(data)
                .map_err(|e| StorageError::DecompressionError(e.to_string()))?
        } else {
            data.to_vec()
        };
        
        // NOTE: See surrounding markdown for full details.
        GeometryStore::from_external_bytes(&bytes)
            .map_err(|e| StorageError::SerializationError(e.to_string()))
    }
}
```

> 复核备注：当前代码库 `hycad-commands/src/storage_engine.rs` 仍以 `bincode + zstd` 为主。
> 本节属于目标架构，实施时需要先完成兼容迁移（旧数据读、增量写新格式、回滚开关）。

---

## 五、WASM 入口点改造

### 5.1 lib.rs 改造

```rust
// hycad-app-cloud/src/lib.rs

#[wasm_bindgen]
impl CloudApp {
    /// NOTE: See surrounding markdown for full description.
    pub fn load_geometry_rkyv(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        // NOTE: See surrounding markdown for full details.
        let store = GeometryStore::from_external_bytes(bytes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        
        // NOTE: See surrounding markdown for full details.
        self.renderer.set_geometry(store);
        
        // NOTE: See surrounding markdown for full details.
        self.invalidate_view();
        
        Ok(())
    }
    
    /// NOTE: See surrounding markdown for full description.
    pub fn add_entity(&mut self, entity_js: JsValue) -> Result<(), JsValue> {
        // NOTE: See surrounding markdown for full details.
        let geometry = self.renderer.geometry_store.ensure_owned();
        let entity: Entity = serde_wasm_bindgen::from_value(entity_js)?;
        geometry.add_entity(entity);
        self.invalidate_view();
        Ok(())
    }
}
```

---

## 六、实施检查清单

### P0: I/O 统一（预计 2-3 周）

- [ ] 创建 `AlignedBytes` 类型
- [ ] 创建 `GeometryStore` enum
- [ ] 修改 `storage_engine.rs` 使用 rkyv
- [ ] 修改 `load_geometry_rkyv()` 返回 `Archived` 模式
- [ ] 添加版本头验证
- [ ] 单元测试：验证加载性能提升

### P1: 零拷贝渲染（预计 4-6 周）

- [ ] 定义 `GeometryRead` trait
- [ ] 为 `GeometryData` 实现 trait
- [ ] 为 `ArchivedGeometryData` 实现 trait
- [ ] 创建 `GeometryView` 和 `EntityRef` 包装
- [ ] 改造 `BatchManager::update_from_geometry_view()`
- [ ] 改造 `Renderer` 使用 `GeometryStore`
- [ ] 集成测试：验证渲染正确性
- [ ] 性能基准：对比改造前后的内存峰值和 CPU 时间

---

## 七、预期收益

| 指标 | 改造前 | 改造后 | 提升 |
|------|--------|--------|------|
| 大图纸加载 CPU 时间 | 100% | ~40% | **60%+** |
| 加载期内存峰值 | 100% | ~50% | **50%+** |
| 首帧渲染时间 | 100% | ~30% | **70%+** |
| 协作增量帧带宽 | 100% | ~50% | **50%+** |

---

## 八、风险与缓解

| 风险 | 缓解措施 |
|------|----------|
| ArchivedEntity 方法不齐全 | 自动 derive 或手动补齐 |
| HashMap 迭代顺序不稳定 | version_control 中按 EntityId 排序后再 hash |
| 旧格式兼容 | SnapshotHeader 版本号 + serde 兜底路径 |
| 编辑频繁导致频繁转换 | 一旦转换为 Owned，保持 Owned 直到显式重新加载 |

---

## 九、可执行任务看板（rkyv 主线）

> 用法：按 ID 顺序执行；第一个“未完成且前置已满足”的任务就是下一步。

| ID | 任务 | 前置 | 验收标准 |
|---|---|---|---|
| R0 | 建立性能基线（加载/首帧/内存峰值） | 无 | 固定样本图纸输出基线报告，可重复对比 |
| R1 | 引入 `AlignedBytes` 与外部输入 size 限制 | R0 | 外部数据有一次校验 + 上限保护；异常输入不 panic |
| R2 | 实现 `GeometryStore::{Archived, Owned}` 基础容器 | R1 | 新增容器不破坏旧路径，单元测试通过 |
| R3 | `CloudApp::load_geometry_rkyv` 改为优先 `Archived` 装载 | R2 | 加载阶段不再强制 owned 反序列化 |
| R4 | `Renderer/BatchManager` 增加只读视图访问层（`GeometryView`） | R3 | 只读遍历路径可同时处理 archived/owned |
| R5 | 编辑命令触发 `ensure_owned()` 惰性 materialize | R4 | 仅编辑路径触发反序列化，渲染路径保持零拷贝 |
| R6 | `storage_engine` 迁移为 rkyv snapshot/delta（保留旧格式读取） | R3 | 新写入走新格式，旧数据可读，带灰度开关 |
| R7 | 增量帧策略（delta + 周期 keyframe） | R6 | 长会话重放时间稳定，不因 delta 链增长退化 |
| R8 | 端到端压测与回归门禁 | R5/R6 | CPU、内存、带宽指标达到目标并纳入 CI |

### R0 基线工具（已落地）
- 命令：`cargo run -p hycad-parser --bin perf_baseline -- <input.dxf> --iterations 5`
- 输出：默认写入 `artifacts/perf-baseline/<input>-<timestamp>.json`
- 可选：`--output <path>` 指定报告路径
- 指标：`parse/snapshot_encode/snapshot_decode/first_frame_prep/total` 与 `peak_rss_mb`

### R0/R8 建议指标
- 加载 CPU 时间：较基线降低 >= 40%（阶段目标），最终 >= 60%。
- 首帧时间：较基线降低 >= 30%（阶段目标），最终 >= 70%。
- 内存峰值：较基线降低 >= 30%（阶段目标），最终 >= 50%。
- 协作增量带宽：较基线降低 >= 30%（阶段目标），最终 >= 50%。

---

## 十、高性能库升级路线（与 rkyv 并行推进）

> 原则：先“架构落地”，再“版本升级”；避免在关键路径同时做 API 迁移和行为迁移。

### 10.1 rkyv
- 当前：`0.7`（`validation` + `uuid`）。
- 路线：先完成 `R1-R6` 的零拷贝链路，再评估升级到 `0.8`。
- 注意：升级前锁定序列化格式、feature 组合和跨版本回归样本。

### 10.2 rayon
- 当前：子模块版本不一致（1.8/1.10）。
- 路线：统一到同一小版本（建议 `1.11.x`），并加并行阈值（小任务走单线程）。
- 验收：大图纸阶段耗时下降，小图纸无回退。

### 10.3 tokio
- 当前：多模块版本与 feature 组合不一致。
- 路线：统一到同一主线版本，明确 Web 端仅使用可用 feature（`rt/time/sync/io-util`）。
- 验收：协作和加载链路不阻塞交互主链路。

### 10.4 glyphon / 文本栈
- 当前：`glyphon` 使用 git 分支。
- 路线：在文本路径稳定后改为可复现版本（固定 release/tag），减少上游漂移风险。
- 验收：文本渲染结果与性能指标稳定，可重复构建。

### 10.5 zstd
- 当前：已用于存储压缩。
- 路线：先保持 level 3，后续基于基线调参；避免过早提高压缩级别引起 CPU 反噬。
- 验收：存储体积下降与 CPU 开销平衡在目标范围。

---

## 十一、执行顺序（建议）

1. `R0 -> R1 -> R2 -> R3`：先打通“只读零拷贝加载”最短链路。
2. `R4 -> R5`：完成渲染/编辑分流，拿到核心收益。
3. `R6 -> R7`：迁移存储与协作链路，建立长期可维护格式。
4. `R8`：压测收口后，再进行 rkyv/rayon/tokio/glyphon 的版本统一升级。

> 决策规则：如果当前任务会影响数据兼容，先做可回滚开关与双读路径；否则不进入实现阶段。

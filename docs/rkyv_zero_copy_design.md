# rkyv 零拷贝架构设计（P0/P1）

> **目标**：最大化 rkyv 收益，实现真正的零拷贝访问，降低大图纸加载/渲染的 CPU 开销和内存峰值。

---

## 一、核心设计：GeometryStore 容器

### 1.1 设计理念

```
┌─────────────────────────────────────────────────────────────────┐
│                        GeometryStore                            │
├─────────────────────────────────────────────────────────────────┤
│  ┌─────────────────────┐    ┌─────────────────────────────────┐ │
│  │  Archived 模式       │    │  Owned 模式                     │ │
│  │  (只读零拷贝)        │    │  (可编辑)                        │ │
│  │                     │    │                                 │ │
│  │  • 渲染遍历 ✅       │    │  • 实体增删改 ✅                 │ │
│  │  • 索引构建 ✅       │    │  • 编辑命令 ✅                   │ │
│  │  • 边界计算 ✅       │    │  • 序列化回存 ✅                 │ │
│  │                     │    │                                 │ │
│  │  内存开销：≈0       │    │  内存开销：完整结构              │ │
│  └─────────────────────┘    └─────────────────────────────────┘ │
│                                                                 │
│  转换：Archived → Owned（按需，仅编辑时触发）                    │
└─────────────────────────────────────────────────────────────────┘
```

### 1.2 核心类型定义

```rust
// hycad-core-types/src/geometry_store.rs

use rkyv::{AlignedVec, archived_root, check_archived_root};
use std::sync::Arc;

/// rkyv 对齐的字节缓冲区，支持零拷贝访问
pub struct AlignedBytes {
    /// 对齐的字节数据（rkyv 要求 16 字节对齐）
    data: AlignedVec,
}

impl AlignedBytes {
    /// 从外部输入创建（网络/磁盘），执行一次性校验
    pub fn from_external(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let mut aligned = AlignedVec::with_capacity(bytes.len());
        aligned.extend_from_slice(bytes);
        
        // 外部输入：强制 bytecheck 验证（只做一次！）
        check_archived_root::<GeometryData>(&aligned)
            .map_err(|e| RkyvGeometryError::Validate(e.to_string()))?;
        
        Ok(Self { data: aligned })
    }
    
    /// 从内部序列化创建（已知安全，跳过校验）
    pub fn from_internal(aligned: AlignedVec) -> Self {
        Self { data: aligned }
    }
    
    /// 获取 Archived 视图（零开销）
    #[inline]
    pub fn as_archived(&self) -> &ArchivedGeometryData {
        // SAFETY: 构造时已验证，或来自内部序列化
        unsafe { archived_root::<GeometryData>(&self.data) }
    }
    
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// 几何数据的统一容器：支持零拷贝读取 + 按需编辑
pub enum GeometryStore {
    /// 零拷贝归档模式：直接访问 rkyv 视图，不分配内存
    Archived {
        /// 对齐的字节数据（可能来自网络/磁盘/缓存）
        bytes: Arc<AlignedBytes>,
        /// 缓存的边界框（避免每次重算）
        cached_bounds: Option<BoundingBox>,
    },
    
    /// 拥有模式：完整的 Rust 结构，支持增删改
    Owned(GeometryData),
}

impl GeometryStore {
    /// 从外部字节创建（网络/磁盘输入）
    pub fn from_external_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let aligned = AlignedBytes::from_external(bytes)?;
        Ok(Self::Archived {
            bytes: Arc::new(aligned),
            cached_bounds: None,
        })
    }
    
    /// 从已有 GeometryData 创建
    pub fn from_owned(data: GeometryData) -> Self {
        Self::Owned(data)
    }
    
    /// 确保可编辑（懒惰转换）
    pub fn ensure_owned(&mut self) -> &mut GeometryData {
        if let GeometryStore::Archived { bytes, .. } = self {
            // 仅在需要编辑时才反序列化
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
    
    /// 获取只读视图（用于渲染/索引构建）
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
    
    /// 序列化为 rkyv 字节（用于存储/网络传输）
    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        match self {
            GeometryStore::Archived { bytes, .. } => {
                // 已经是 rkyv 格式，直接返回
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

/// 几何数据的只读访问接口
/// 
/// 这个 trait 统一了 `GeometryData` 和 `ArchivedGeometryData` 的访问方式，
/// 使渲染器和批处理管理器可以透明地处理两种数据源。
pub trait GeometryRead {
    /// 关联的实体类型
    type Entity<'a> where Self: 'a;
    
    /// 关联的图层类型
    type Layer<'a> where Self: 'a;
    
    /// 获取所有实体的迭代器
    fn entities(&self) -> impl Iterator<Item = Self::Entity<'_>>;
    
    /// 获取实体数量
    fn entity_count(&self) -> usize;
    
    /// 获取所有图层的迭代器
    fn layers(&self) -> impl Iterator<Item = Self::Layer<'_>>;
    
    /// 获取全局边界框
    fn bounds(&self) -> BoundingBox;
    
    /// 根据 ID 查找实体
    fn find_entity(&self, id: EntityId) -> Option<Self::Entity<'_>>;
}

/// GeometryData 的实现（owned 模式）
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

/// ArchivedGeometryData 的实现（零拷贝模式）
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
        // ArchivedBoundingBox → BoundingBox 转换（轻量）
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
/// 统一的几何视图包装
pub enum GeometryView<'a> {
    Archived(&'a ArchivedGeometryData),
    Owned(&'a GeometryData),
}

impl<'a> GeometryView<'a> {
    /// 遍历所有实体（统一回调接口）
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

/// 实体引用包装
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
    
    /// 提取线段数据（渲染用）
    pub fn as_line(&self) -> Option<LineData> {
        match self {
            EntityRef::Archived(e) => e.as_line(),
            EntityRef::Owned(e) => e.as_line(),
        }
    }
    
    /// 提取圆数据（渲染用）
    pub fn as_circle(&self) -> Option<CircleData> {
        match self {
            EntityRef::Archived(e) => e.as_circle(),
            EntityRef::Owned(e) => e.as_circle(),
        }
    }
    
    // ... 其他实体类型
}

/// 轻量的线段数据（用于渲染，避免复制整个 Entity）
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
    /// 改造前：接受 owned GeometryData
    // pub fn update_from_geometry(&mut self, geometry: &GeometryData) { ... }
    
    /// 改造后：接受 GeometryView（支持零拷贝）
    pub fn update_from_geometry_view(&mut self, view: GeometryView<'_>) {
        self.clear();
        
        view.for_each_entity(|entity_ref| {
            match entity_ref {
                EntityRef::Archived(e) | EntityRef::Owned(e) => {
                    // 统一处理逻辑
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
    /// 改造后：使用 GeometryStore
    pub fn set_geometry(&mut self, store: GeometryStore) {
        self.geometry_store = store;
        self.needs_buffer_update = true;
    }
    
    pub fn update_buffers(&mut self) {
        let view = self.geometry_store.as_geometry_view();
        self.batch_manager.update_from_geometry_view(view);
        // ... GPU buffer 更新
    }
}
```

---

## 四、存储层改造（P0）

### 4.1 storage_engine.rs 改造

```rust
// hycad-commands/src/storage_engine.rs

impl CompressedStorage {
    /// 改造后：使用 rkyv + zstd
    pub fn compress_scene(scene: &SceneSnapshot) -> Result<Vec<u8>, StorageError> {
        // P0: 统一使用 rkyv 序列化
        let rkyv_bytes = scene.geometry.serialize_snapshot()
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        
        // 大于阈值才压缩
        if rkyv_bytes.len() > COMPRESSION_THRESHOLD {
            zstd::encode_all(&rkyv_bytes[..], 3)
                .map_err(|e| StorageError::CompressionError(e.to_string()))
        } else {
            Ok(rkyv_bytes)
        }
    }
    
    pub fn decompress_scene(data: &[u8]) -> Result<GeometryStore, StorageError> {
        // 尝试解压
        let bytes = if is_zstd_compressed(data) {
            zstd::decode_all(data)
                .map_err(|e| StorageError::DecompressionError(e.to_string()))?
        } else {
            data.to_vec()
        };
        
        // 返回 GeometryStore::Archived（零拷贝模式）
        GeometryStore::from_external_bytes(&bytes)
            .map_err(|e| StorageError::SerializationError(e.to_string()))
    }
}
```

---

## 五、WASM 入口点改造

### 5.1 lib.rs 改造

```rust
// hycad-app-cloud/src/lib.rs

#[wasm_bindgen]
impl CloudApp {
    /// 加载几何数据（零拷贝模式）
    pub fn load_geometry_rkyv(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        // 直接创建 Archived 模式的 GeometryStore
        let store = GeometryStore::from_external_bytes(bytes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        
        // 设置到渲染器（此时不会反序列化！）
        self.renderer.set_geometry(store);
        
        // 立即可以渲染，无需等待反序列化
        self.invalidate_view();
        
        Ok(())
    }
    
    /// 编辑操作时才触发转换
    pub fn add_entity(&mut self, entity_js: JsValue) -> Result<(), JsValue> {
        // 此时才会 materialize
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

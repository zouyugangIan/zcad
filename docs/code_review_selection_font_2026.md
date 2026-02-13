# Code Review: 选择后图形消失 & 字体方块问题 — 严格根因分析与修复方案

**审查日期**: 2026-02-10  
**审查级别**: 严格 / 彻底  
**审查范围**: 选择渲染管线、字体加载链路、事件驱动渲染循环

---

## 一、总体评价

经过对以下核心文件的逐行分析：

| 文件 | 角色 |
|------|------|
| `hycad-core/src/renderer.rs` | GPU 渲染主循环、选择 overlay 渲染 |
| `hycad-core/src/text_renderer_gpu.rs` | glyphon GPU 文字渲染 |
| `hycad-core/src/text_layout_cache.rs` | 文字布局缓存与字体解析 |
| `hycad-core-types/src/font_mapper.rs` | CAD 字体 → Web 字体映射 |
| `hycad-app-cloud/src/lib.rs` | WASM 前端入口、选择逻辑 |
| `hycad-app-cloud/index.html` | JS 事件循环与渲染调度 |

**结论**: 两个问题的根因都不在"选择逻辑"或"字体映射表"本身，而在于 **架构链路的断裂点**。改了三次没改对，是因为每次修改都在修症状而非根因。

---

## 二、问题 1：选择之后看不到图形

### 2.1 现行代码流程分析

```
用户点击 → JS mouseup handler
  → select_entity_at_point(app, x, y, modifier)  [WASM FFI]
    → lib.rs::select_entity_at_point()
      → self.apply_selection_modifier(ids, modifier)
      → self.sync_selection_highlights()
        → renderer.replace_selection_highlights(&ids)
          → self.highlighted_entities = new set
          → self.finalize_selection_change()
            → self.selection_overlay_dirty = true
            → [如果 !selection_overlay_enabled] → self.update_buffers() !!
      → self.schedule_selection_redraw()
        → renderer.invalidate_selection()  // 只设 dirty flag
  → scheduleRenderFrame()  // JS 侧调度下一帧
```

### 2.2 根因 #1 —— `finalize_selection_change` 中的 `update_buffers()` 条件陷阱

**文件**: `renderer.rs:1437-1445`

```rust
fn finalize_selection_change(&mut self) {
    self.sync_selection_mask();
    self.selection_overlay_dirty = true;
    if !self.selection_overlay_enabled {
        // Fallback mode keeps behavior parity with legacy path
        // where selection state is baked into base geometry buffers.
        self.update_buffers();  // ⚠️ 这里会重建所有 GPU buffers
    }
}
```

**问题**: 当 `selection_overlay_enabled == false` 时（这是一个运行时可变状态），每次选择都会调用 `update_buffers()`。而 `update_buffers()` 重建 line/circle/triangle 的实例缓冲区时，会基于当前的 `BatchManager` 状态。如果此时 `BatchManager` 内部的图层可见性状态或实体索引不一致，就会导致缓冲区被清空或错位。

**但更关键的根因不在这里——**

### 2.3 根因 #2 —— `rebuild_selection_overlay_buffers` 中的数据竞争

**文件**: `renderer.rs:3774-3786`

```rust
{
    let selected_ids: Vec<EntityId> = self.selection_mask.selected_ids().copied().collect();
    let preselected_ids: Vec<EntityId> = self.selection_mask.preselected_ids().copied().collect();
    let (all_lines, all_circles) = {
        let (lines_ref, circles_ref) =
            self.batch_manager.get_line_and_circle_instances_ref();
        (lines_ref.to_vec(), circles_ref.to_vec())  // ⚠️ 全量拷贝！
    };
    let all_triangles = {
        let triangles_ref = self.batch_manager.get_triangle_instances_ref();
        triangles_ref.to_vec()  // ⚠️ 又一个全量拷贝
    };
```

**严重问题**:
1. **每次选择都全量拷贝所有图元实例数据** — 如果图面有 100k 线段，每次选择/取消选择就要拷贝 100k × sizeof(LineInstance) 的数据。这会导致帧延迟飙升。
2. `combined_line_range_for_entity` 返回的 `(start, count)` 是基于 **当前 BatchManager 状态的索引**。如果在 `update_buffers()` 和 `rebuild_selection_overlay_buffers()` 之间，BatchManager 的内部排序发生了变化（例如图层可见性切换导致实例重排），那么索引会指向错误的数据——这就是 **选择后图形消失** 的核心原因。

### 2.4 根因 #3 —— 事件驱动渲染中的"只 dirty 不渲染"路径

**文件**: `renderer.rs:882-888` 和 `index.html:5329-5376`

渲染循环是事件驱动的：

```javascript
// index.html
renderFrame = function render() {
    animationId = null;
    // ...
    const needsRender = app.needs_render();
    if (needsRender) {
        app.render();
    }
    // ...
    const shouldContinue = renderRequested || hasPendingInput() || app.needs_render();
    renderRequested = false;
    if (shouldContinue) {
        scheduleRenderFrame();
    }
};
```

```rust
// renderer.rs
pub fn needs_render(&self) -> bool {
    self.view_dirty || self.geometry_dirty || self.layers_dirty
        || self.selection_dirty || self.viewport_dirty
}

pub fn mark_clean(&mut self) {
    // ... 所有 dirty flags 置 false
}
```

**关键路径**:
- `select_entity_at_point` 在 Rust 侧调用 `invalidate_selection()` → 设置 `selection_dirty = true`
- JS 侧调用 `scheduleRenderFrame()`
- 下一帧 `renderFrame` 被调度，`needs_render()` 返回 `true`
- `app.render()` 被调用
- 在 `render()` 内部，`rebuild_selection_overlay_buffers()` 在主渲染 pass 之前执行
- 然后 `mark_clean()` 清除所有 dirty flags

**潜在问题**: 如果 `render()` 在执行过程中遇到 surface error（Timeout/Lost/Outdated），它会 `return Ok(())` 但只重设 `view_dirty`，不会重设 `selection_dirty`。这看起来没问题，但问题在于 `rebuild_selection_overlay_buffers()` 在 `render()` 函数开头已经执行了，而且设置了 `self.selection_overlay_dirty = false`。所以如果 surface error 发生在 overlay rebuild 之后，overlay 数据已经被构建但没有被渲染，下一帧又因为 `selection_overlay_dirty` 已经是 false 而不会重建。

### 2.5 根因 #4 —— `is_entity_on_visible_layer` 的遗漏检查

**文件**: `renderer.rs:3789`

```rust
for entity_id in selected_ids.iter() {
    if !self.is_entity_on_visible_layer(entity_id) {
        continue;  // 跳过不可见图层的实体
    }
    // ... 构建 overlay 几何
}
```

这个检查是正确的。但问题在于 **base geometry 渲染** 使用的是 `BatchManager` 的 `layer_draw_ranges()` 来控制图层可见性（通过 `range.visible` 过滤），而 overlay 渲染使用的是 `is_entity_on_visible_layer()` — 这两个检查可能不一致。

---

## 三、问题 1 修复方案（2026 最佳实践）

### Fix 1.1: 消除 overlay 重建中的全量拷贝

**当前代码**（`renderer.rs:3778-3786`）做了全量 `.to_vec()`，应改为 **只拷贝选中实体对应的实例**：

```rust
// 修复后：只提取选中实体的实例，不再全量拷贝
fn rebuild_selection_overlay_buffers(&mut self) {
    if !self.selection_overlay_dirty { return; }
    self.selection_overlay_dirty = false;

    if !self.selection_overlay_enabled || self.selection_mask.is_empty() {
        // ... 清空所有 overlay buffers (same as current)
        return;
    }

    let mut overlay_lines = std::mem::take(&mut self.selection_overlay_line_scratch);
    let mut overlay_circles = std::mem::take(&mut self.selection_overlay_circle_scratch);
    let mut overlay_triangles = std::mem::take(&mut self.selection_overlay_triangle_scratch);
    overlay_lines.clear();
    overlay_circles.clear();
    overlay_triangles.clear();

    let lineweight_enabled = self.lineweight_resolver.is_display_enabled();
    let lineweight_scale = self.lineweight_resolver.display_scale();

    // 直接通过 entity_id → geometry 查找，不再依赖 batch_manager 的索引
    let selected_ids: Vec<EntityId> = self.selection_mask.selected_ids().copied().collect();
    let preselected_ids: Vec<EntityId> = self.selection_mask.preselected_ids().copied().collect();

    // 使用引用方式访问，避免全量拷贝
    let (lines_ref, circles_ref) = self.batch_manager.get_line_and_circle_instances_ref();
    let triangles_ref = self.batch_manager.get_triangle_instances_ref();

    for &entity_id in &selected_ids {
        if !self.is_entity_on_visible_layer(&entity_id) { continue; }
        Self::collect_entity_overlay(
            &self.batch_manager, lines_ref, circles_ref, triangles_ref,
            entity_id, self.highlight_color, lineweight_enabled, lineweight_scale,
            &mut overlay_lines, &mut overlay_circles, &mut overlay_triangles,
        );
    }

    for &entity_id in &preselected_ids {
        if self.selection_mask.classify(&entity_id) == SelectionMaskClass::Selected
            || !self.is_entity_on_visible_layer(&entity_id) { continue; }
        Self::collect_entity_overlay(
            &self.batch_manager, lines_ref, circles_ref, triangles_ref,
            entity_id, self.prehighlight_color, lineweight_enabled, lineweight_scale,
            &mut overlay_lines, &mut overlay_circles, &mut overlay_triangles,
        );
    }

    // ... rest is same (create GPU buffers)
}
```

### Fix 1.2: 消除 surface error 后的 overlay 状态不一致

在 `render()` 函数中，将 `rebuild_selection_overlay_buffers()` 的调用 **移到** surface texture 成功获取之后：

```rust
// 当前位置（renderer.rs:2262）- 在 surface texture 获取之前
// 应该移到 surface texture 获取成功之后（大约 line 2265 之后）

// 修复：确保 overlay rebuild 和渲染在同一帧内是原子的
let output = match output_result {
    Ok(frame) => frame,
    Err(wgpu::SurfaceError::Timeout) => {
        // ... recovery path, DON'T rebuild overlay yet
        return Ok(());
    }
    // ... other error paths
};

// NOW rebuild overlay (guaranteed to be rendered in this frame)
if self.selection_overlay_dirty {
    self.rebuild_selection_overlay_buffers();
}
```

### Fix 1.3: 确保 `scheduleRenderFrame` 在选择后立即触发

当前代码在 JS 侧已经调用了 `scheduleRenderFrame()`，这是正确的。但需要确保 WASM 侧的 `invalidate_selection()` 被正确调用。检查发现 `schedule_selection_redraw` 调用了 `renderer.invalidate_selection()`，但这只是设置了 `render_state.selection_dirty`，而 **没有** 设置 `selection_overlay_dirty`。

```rust
// 当前代码 (lib.rs:3015-3019)
fn schedule_selection_redraw(&mut self) {
    if let Some(renderer) = &mut self.renderer {
        renderer.invalidate_selection(); // 只设 render_state.selection_dirty
    }
}
```

但 `sync_selection_highlights` (lib.rs:3006-3011) 中调用的 `replace_selection_highlights` 已经通过 `finalize_selection_change` 设置了 `selection_overlay_dirty = true`。所以这里其实有**双重路径**：

1. `sync_selection_highlights` → `replace_selection_highlights` → `finalize_selection_change` → `selection_overlay_dirty = true`
2. `schedule_selection_redraw` → `invalidate_selection` → `render_state.selection_dirty = true`

两个状态需要同步，但它们目前是独立设置的。如果只执行了路径 2 而没有执行路径 1（这在某些代码路径下是可能的），overlay 不会重建。

---

## 四、问题 2：部分字体仍显示为方块（Tofu）

### 4.1 当前字体加载架构

```
[编译时嵌入]
  ├── Roboto-Regular.ttf (拉丁文主字体, 515KB)
  ├── wqy-microhei.ttc (中文回退, 5.2MB)
  └── NotoSansSymbols2-Regular.ttf (符号回退, 657KB)

[运行时从 Google Fonts 动态加载]
  ├── preloadCadTextFonts() → ensureGoogleFontLink()
  │   加载 DXF 中引用的字体名对应的 Google Font
  └── font_mapper.rs 的映射结果作为 primary font
```

### 4.2 根因 #1 —— glyphon FontSystem 和浏览器 CSS 字体是两套独立的系统

**这是最关键的根因，也是三次修改都没改到的核心问题。**

`text_renderer_gpu.rs` 使用 glyphon 进行 GPU 文本渲染。glyphon 管理自己的 `FontSystem`，和浏览器的 CSS `@font-face` 是**完全独立**的。

```rust
// text_renderer_gpu.rs:128-153
let mut font_system = FontSystem::new();
font_system.db_mut().load_font_data(ROBOTO_FONT.to_vec());
font_system.db_mut().load_font_data(CHINESE_FONT.to_vec());
font_system.db_mut().load_font_data(SYMBOLS_FONT.to_vec());
```

而 `preloadCadTextFonts()` 在 JS 中通过 `ensureGoogleFontLink()` 加载 Google Fonts：

```javascript
// index.html:1834-1858
function preloadCadTextFonts() {
    // ... 从 WASM 获取字体库存
    for (const family of primaryFonts) {
        ensureGoogleFontLink(family);  // 只加载到浏览器 CSS！
    }
}
```

**这两个系统完全不通信！** Google Fonts 加载到浏览器后，glyphon 的 FontSystem 根本看不到这些字体。所以：

- FontMapper 映射 "宋体" → "Noto Serif SC" ✓（映射是对的）
- JS 动态加载 "Noto Serif SC" 到浏览器 ✓（下载是对的）
- glyphon FontSystem 查找 "Noto Serif SC" → **找不到** ✗
- `resolve_primary_family` 用 `family_exists()` 检查 → 回退到 fallback chain
- 最终落到嵌入的 WenQuanYi Micro Hei — 如果这个字体也没有对应 glyph → **方块**

### 4.3 根因 #2 —— WenQuanYi Micro Hei 覆盖不完整

嵌入的 `wqy-microhei.ttc` (5.2MB) 是一个轻量级中文字体，它的 glyph 覆盖范围有限：

- 不包含日文独有汉字（JIS X 0208 扩展区）
- 不包含韩文独有汉字（KS X 1001 扩展区）
- 不包含 CJK 扩展 B/C/D/E/F 区的罕见字符
- 不包含大量特殊符号（如 %%C → Φ 直径符号需要 Symbols 字体）

当 DXF 文件中包含这些字符时，WenQuanYi 没有对应 glyph，但嵌入的 NotoSansSymbols2 只覆盖符号，也没有这些 CJK glyph → **方块**。

### 4.4 根因 #3 —— `resolve_primary_family` 的回退链不够深

**文件**: `text_layout_cache.rs:564-590`

```rust
fn resolve_primary_family(
    font_system: &FontSystem,
    font_family: &str,
    fallback_chain: &[String],
) -> Option<String> {
    let mut candidates = Vec::<String>::new();
    if !primary.is_empty() {
        candidates.push(primary.to_string());
    }
    for fallback in fallback_chain {
        // ...
        candidates.push(candidate.to_string());
    }
    candidates.into_iter().find(|candidate| Self::family_exists(font_system, candidate))
}
```

这个函数做的是 **family 级别的检查**（字体族是否存在于 FontSystem），不是 **glyph 级别的检查**（该字体是否包含目标字符的 glyph）。

所以即使 "WenQuanYi Micro Hei" 通过了 `family_exists()` 检查，但它可能不包含目标字符的 glyph — glyphon 在 shaping 阶段会用 `.notdef` glyph（方块）替代。

### 4.5 根因 #4 —— `Attrs::new().family(Family::Name(...))` 只指定了 primary font

```rust
// text_layout_cache.rs:322-333
buffer.set_text(
    font_system,
    &work.content,
    &if let Some(active_family) = resolved_family.as_deref() {
        Attrs::new().family(Family::Name(active_family))
    } else if work.font_family.is_empty() {
        Attrs::new().family(Family::SansSerif)
    } else {
        Attrs::new().family(Family::Name(work.font_family.as_str()))
    },
    Shaping::Advanced,
);
```

**严重问题**: 这里 `Attrs::new().family(Family::Name(...))` 只指定了 **一个** 字体族。glyphon/cosmic-text 的 Attrs 不支持直接指定 fallback chain — 它依赖 FontSystem 内部的 fallback 机制。

但 glyphon 的 FontSystem 内部 fallback 只会在以下情况生效：
1. 指定的字体族在 FontSystem 中存在
2. 该字体族没有目标 glyph
3. FontSystem 中有其他字体包含目标 glyph

这意味着 glyphon 内部的 fallback **确实会工作**，但前提是 FontSystem 中注册的字体足够覆盖所需字符。当前只嵌入了 3 个字体文件，覆盖不足。

---

## 五、问题 2 修复方案（2026 最佳实践）

### Fix 2.1: 嵌入 Noto Sans SC 替代 WenQuanYi Micro Hei

**Noto Sans SC** 是 Google 官方的简体中文字体，覆盖 CJK 统一汉字基本区 + 扩展 A + 部分扩展 B，共约 44,000+ 字形，是 WenQuanYi 的超集。

```
# 下载 Noto Sans SC Regular
wget -O hycad-core/assets/fonts/NotoSansSC-Regular.ttf \
  https://github.com/notofonts/noto-cjk/raw/main/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf
```

优势：
- Google 开源，无许可证问题
- OTF Subset 版本约 8-9MB（比完整 CJK 字体包的 16MB 小得多）
- 覆盖 GB 2312、GB 18030 基本集，几乎所有常见中日韩字符

### Fix 2.2: 添加 Noto Sans JP / Noto Sans KR（可选，但推荐）

如果需要支持日文和韩文 DXF 文件：

```
NotoSansJP-Regular.otf  (~4MB subset)
NotoSansKR-Regular.otf  (~4MB subset)
```

### Fix 2.3: 实现字体运行时动态加载到 glyphon FontSystem

**这是最关键的修复** — 在 JS 侧下载的 Google Fonts 数据需要传入 WASM 侧的 glyphon FontSystem：

```rust
// 新增 WASM API (lib.rs)
#[wasm_bindgen]
pub fn load_font_data(app: &mut CloudApp, font_data: &[u8], family_name: &str) -> bool {
    if let Some(renderer) = &mut app.renderer {
        if let Some(text_renderer) = renderer.text_renderer_mut() {
            text_renderer.load_font_data(font_data.to_vec());
            log::info!("[FONT] Loaded '{}' ({} bytes) into glyphon FontSystem",
                       family_name, font_data.len());
            return true;
        }
    }
    false
}
```

```rust
// GpuTextRenderer 新增方法
impl GpuTextRenderer {
    pub fn load_font_data(&mut self, data: Vec<u8>) {
        self.font_system.db_mut().load_font_data(data);
        // 重新检查字体就绪状态
        self.font_readiness = Self::build_font_readiness_probe(&self.font_system);
        // 清除文本缓存，强制用新字体重新 shape
        self.text_cache.clear_all();
    }
}
```

```javascript
// index.html - 增强后的 preloadCadTextFonts
async function preloadCadTextFonts() {
    // ... 现有逻辑
    
    // 新增：将下载的字体数据传入 WASM
    for (const family of [...primaryFonts, ...fallbackFonts]) {
        try {
            const fontUrl = buildGoogleFontUrl(family);
            const response = await fetch(fontUrl);
            if (response.ok) {
                const fontData = new Uint8Array(await response.arrayBuffer());
                load_font_data(app, fontData, family);
            }
        } catch (err) {
            console.warn(`[FONT] Failed to load ${family} into WASM:`, err);
        }
    }
}
```

### Fix 2.4: 改进 FontMapper 的 CJK 检测

当前 `detect_script_hint` 只检测了 CJK 统一汉字基本区 (`U+4E00..U+9FFF`)，应该扩展到：

```rust
fn detect_script_hint(original: &str, lower: &str, is_shx: bool) -> Option<TextScript> {
    if original.chars().any(|ch| is_cjk_char(ch))
        || lower.contains("cjk") || lower.contains("han")
        // ... existing checks
    {
        return Some(TextScript::Cjk);
    }
    // ...
}

fn is_cjk_char(ch: char) -> bool {
    matches!(ch as u32,
        0x4E00..=0x9FFF    // CJK 统一汉字基本区
        | 0x3400..=0x4DBF  // CJK 统一汉字扩展 A
        | 0x20000..=0x2A6DF // CJK 统一汉字扩展 B
        | 0x2A700..=0x2B73F // CJK 统一汉字扩展 C
        | 0x2B740..=0x2B81F // CJK 统一汉字扩展 D
        | 0xF900..=0xFAFF  // CJK 兼容汉字
        | 0x2F800..=0x2FA1F // CJK 兼容汉字补充
        | 0x3000..=0x303F  // CJK 标点符号
        | 0xFF00..=0xFFEF  // 全角形式
        | 0x3040..=0x309F  // 平假名
        | 0x30A0..=0x30FF  // 片假名
        | 0xAC00..=0xD7AF  // 韩文音节
    )
}
```

### Fix 2.5: 在 `set_text` 中使用 per-run Attrs 实现真正的字体级联

glyphon/cosmic-text 支持 `rich text`（per-span attributes）。利用这一点可以实现更精确的字体级联：

```rust
// 对于混合文本（如 "CAD图纸 - Drawing v2.1"），可以按 Unicode 范围切分 spans
// 每个 span 使用最合适的字体
fn prepare_rich_text_attrs(
    content: &str,
    primary_family: &str,
    cjk_family: &str,
) -> Vec<(&str, Attrs)> {
    let mut spans = Vec::new();
    let mut current_start = 0;
    let mut current_is_cjk = false;
    
    for (i, ch) in content.char_indices() {
        let is_cjk = is_cjk_char(ch);
        if i > 0 && is_cjk != current_is_cjk {
            let slice = &content[current_start..i];
            let family = if current_is_cjk { cjk_family } else { primary_family };
            spans.push((slice, Attrs::new().family(Family::Name(family))));
            current_start = i;
        }
        current_is_cjk = is_cjk;
    }
    
    // Last span
    if current_start < content.len() {
        let slice = &content[current_start..];
        let family = if current_is_cjk { cjk_family } else { primary_family };
        spans.push((slice, Attrs::new().family(Family::Name(family))));
    }
    
    spans
}
```

---

## 六、修复优先级与实施计划

### P0 — 必须立即修复（直接导致两个 bug）

| # | 修复 | 文件 | 复杂度 | 效果 |
|---|------|------|--------|------|
| 1 | `rebuild_selection_overlay_buffers` 移到 surface texture 获取成功之后 | `renderer.rs` | 低 | 消除选择后 overlay 和渲染不同步 |
| 2 | 消除 overlay 重建中的全量 `.to_vec()` | `renderer.rs` | 中 | 消除选择引起的性能骤降和索引错位 |
| 3 | 替换 WenQuanYi 为 Noto Sans SC | `text_renderer_gpu.rs` + 字体文件 | 低 | 覆盖绝大多数 CJK tofu |

### P1 — 本周内修复（防止复发）

| # | 修复 | 文件 | 复杂度 |
|---|------|------|--------|
| 4 | 实现 `load_font_data` WASM API，将 Google Fonts 传入 glyphon | `lib.rs` + `text_renderer_gpu.rs` + `index.html` | 中 |
| 5 | 扩展 CJK 检测范围 | `font_mapper.rs` | 低 |
| 6 | 添加选择后的自动渲染保证 | `lib.rs` | 低 |

### P2 — 本月内改进（架构优化）

| # | 修复 | 文件 | 复杂度 |
|---|------|------|--------|
| 7 | 实现 per-run rich text attrs 的字体级联 | `text_layout_cache.rs` | 高 |
| 8 | 添加字体健康探针的运行时警告 | `text_renderer_gpu.rs` + `index.html` | 中 |

---

## 七、为什么之前三次修改没解决问题

1. **第一次**: 可能修改了 FontMapper 的映射表 → 只影响字体名解析，不影响 glyphon FontSystem 内的实际字体可用性
2. **第二次**: 可能修改了 JS 侧的 Google Font preload → 只影响浏览器 CSS，不影响 WASM 内的 glyphon
3. **第三次**: 可能修改了选择后的 `scheduleRenderFrame` → dirty flag 确实被设了，但 overlay 重建和渲染之间的原子性问题没有被解决

**核心教训**: 这两个问题不是"配置问题"或"调用时序问题"，而是 **架构断裂问题**：
- 选择问题 = overlay 重建和 surface 获取之间的原子性断裂
- 字体问题 = 浏览器字体系统和 WASM FontSystem 之间的通信断裂

---

## 八、验证清单

### 选择功能验证

- [ ] 加载包含多图层的 DXF 文件
- [ ] 点选一个实体 → 应显示青色高亮，图形不消失
- [ ] 框选多个实体 → 应显示所有选中实体高亮
- [ ] 快速连续点选/取消 → 图形始终可见
- [ ] 切换图层可见性后再选择 → 只有可见图层实体被选中和高亮
- [ ] 缩放/平移后选择 → 高亮位置正确

### 字体功能验证

- [ ] 加载包含中文注释的 DXF → 中文无方块
- [ ] 加载包含 SHX 字体引用的 DXF → 替换为等宽字体显示
- [ ] 加载包含特殊符号（%%C 直径、%%D 角度）的 DXF → 符号正常显示
- [ ] 加载包含日文/韩文注释的 DXF → 对应文字无方块（需 P1 修复后）
- [ ] 浏览器控制台无 `glyph_miss` 警告（需 P1 修复后）

---

## 九、实施状态（2026-02-13）

### 9.1 Jobs 完成情况

- [x] Fix 1.1：`rebuild_selection_overlay_buffers` 取消全量实例拷贝路径（已在代码中采用引用 + 按实体收集）
- [x] Fix 1.2：overlay rebuild 保证在 surface texture 获取成功后执行，避免 surface error 帧状态撕裂
- [x] Fix 1.3：`invalidate_selection()` 同步标记 `selection_overlay_dirty`
- [x] Fix 2.1：默认 CJK 内置字体切换为 `NotoSansSC-Regular.otf`
- [x] Fix 2.2：补充 JP/KR 运行时字体源（按需加载，不增加 wasm 初始包体）
- [x] Fix 2.3：新增 `load_runtime_font_data` WASM API，支持 JS → glyphon FontSystem 字体注入
- [x] Fix 2.4：FontMapper CJK 检测扩展到 CJK 扩展区 / 日文假名 / 韩文
- [x] Fix 2.5：`TextLayoutCache` 使用 per-run rich text（按脚本切分 spans）

### 9.2 自动化验证（已通过）

- `cargo check -p hycad-core-types -p hycad-core -p hycad-app-cloud`
- `cargo test -p hycad-core-types detect_script_hint_covers_extended_ranges`
- `cargo test -p hycad-core-types resolve_font_chain_for_cjk`
- `cargo test -p hycad-core split_script_runs_switches_between_latin_and_cjk`
- `cargo test -p hycad-core cjk_char_detection_covers_extended_planes`

> 注：UI 层 DXF 手工验收（选择可见性/字体渲染）仍需按第八节 checklist 在浏览器实机执行。

---

*本文档基于 2026-02-10 的代码状态编写，遵循 2026 WebGPU + WASM 最佳实践。*

我先做了一个快速体检（未改代码），结论是：你不是“基础太差”，而是“学习路径还不够聚焦到高杠杆点”。

1. `cargo check --workspace` 已通过。
2. `cargo test -p hycad-collaboration-server --tests` 已通过（6 个测试）。
3. 渲染核心文件很大：`hycad-core/src/renderer.rs` 有 6791 行，`hycad-core/src/batch_manager.rs` 有 3628 行。
4. 协作服务有可改进的结构点，适合练 Rust 并直接提升稳定性。
5. WGSL 管线很丰富（line/circle/text/cull/tessellation 都有），非常适合“以战练功”。

**你现在最该优先做的 4 件事（每件都能同时提升项目 + Rust/WGSL）**

1. 先修协作服务的房间生命周期和协议语义。  
   `hycad-collaboration-server/src/server.rs:83`、`hycad-collaboration-server/src/server.rs:112`、`hycad-collaboration-server/src/server.rs:173` 在离开/断开时都调用 `get_or_create_room`，会把“不该存在”的房间创建出来。  
   `hycad-collaboration-server/src/server.rs:96` 到 `hycad-collaboration-server/src/server.rs:104` 里，注释说发 SyncStep1 请求状态，但实际发了 `SyncStep2`，而且把 state vector 填到了 update 字段，语义不一致。  
   `hycad-collaboration-server/src/server.rs:186` 到 `hycad-collaboration-server/src/server.rs:191` 广播时持有 room read lock 并 await 发送，容易导致慢客户端拖累。  
   这组改造会练到：`Option`/错误建模、锁粒度、async 并发、协议一致性测试。

2. 把 renderer 里的 `unsafe static mut` 清掉。  
   `hycad-core/src/renderer.rs:3970`、`hycad-core/src/renderer.rs:4050` 现在为了日志计数用了 `static mut`。  
   可以改成 `AtomicUsize` 或放到 renderer 状态里。  
   这件事小但很值钱：你会真正掌握 Rust 并发安全模型，而不是“能跑就行”。

3. 把“GPU culling”做成真正闭环，而不只是 visibility mask。  
   `hycad-core/src/renderer.rs:6320` 到 `hycad-core/src/renderer.rs:6337` 只更新 frustum。  
   `hycad-core/src/renderer.rs:6368` 到 `hycad-core/src/renderer.rs:6383` 的 indirect draw 仍按全部实例数设置。  
   `hycad-core/src/shaders/cull.wgsl:74` 到 `hycad-core/src/shaders/cull.wgsl:76` 把 `indirect.instance_count` 直接写成总数，不是可见数。  
   `hycad-core/src/shaders/line_gpu.wgsl:30`、`hycad-core/src/shaders/circle_gpu.wgsl:40` 只是把不可见实例挪到屏幕外。  
   这表示“裁剪逻辑存在”，但“减少 draw workload”还没完全落地。  
   这组改造是你 WGSL 进阶最好的训练题：原子计数、压缩(compaction)、间接绘制参数。

4. 给 compute tessellation 加容量保护。  
   `hycad-core/src/shaders/tessellation_compute.wgsl:153`、`hycad-core/src/shaders/tessellation_compute.wgsl:154` 直接 atomic 分配顶点/索引，没有容量边界防护。  
   建议把 output capacity 放进 uniform，分配前检查，溢出时标记并降级。  
   这能让你掌握 WGSL 里最重要的“工程化稳定性”，不是只写数学公式。

**你的学习方式要改成“项目驱动的刻意训练”**

1. 每个改造都用同一流程。  
   先写失败测试，再改实现，再跑基准，再写复盘。  
   命令建议：`cargo test -p hycad-collaboration-server --tests`、`cargo test -p hycad-core --test gpu_culling_properties`、`cargo check --workspace`。

2. 每周只啃一个“真实痛点”。  
   不要同时学十个概念。只做一个可交付改造，直到合并。  
   每周输出要包含：一个 PR、一个测试、一个性能或稳定性指标变化。

3. Rust 学习内容和代码位置绑定。  
   并发与锁：`hycad-collaboration-server/src/server.rs:57`。  
   数据布局与 GPU 互操作：`hycad-core/src/vertex.rs:1`。  
   错误建模：`hycad-core-types/src/collab_protocol.rs:48`。  
   大模块拆分：`hycad-core/src/renderer.rs:1`。

4. WGSL 学习内容和 shader 任务绑定。  
   坐标变换与 AA：`hycad-core/src/shaders/line.wgsl:24`。  
   可见性与实例过滤：`hycad-core/src/shaders/line_gpu.wgsl:26`。  
   compute 原子分配：`hycad-core/src/shaders/tessellation_compute.wgsl:137`。  
   frustum 裁剪：`hycad-core/src/shaders/cull.wgsl:59`。

**建议你接下来按这个顺序开工**

1. 第一周做协作服务修复（房间生命周期 + Sync 语义 + ws 集成测试）。
2. 第二周做 renderer 安全清理（去掉 `static mut` + 拆出一个子模块，不要一次全拆）。
3. 第三周做 GPU culling 闭环（先保证“可见数量正确”，再做 compaction 优化）。
4. 第四周做 tessellation 容量保护和异常路径测试。

如果你愿意，我下一步可以直接帮你落地第一个改造包：

1. 修 `hycad-collaboration-server` 的房间生命周期和 Sync 语义，并补真实 websocket 集成测试。
2. 修 `renderer` 的 `unsafe` 计数逻辑，改成原子安全版本。
3. 做 `gpu_culling` 最小闭环版本（先正确，再优化）

不是。书、视频、网络资源只是“输入”，不是“能力”。  
对你现在这个阶段，最佳路径是：`项目实战 + 严格调试闭环 + 受控使用 AI`。

**核心原则**

1. 资源投入比例用 `70/20/10`。
2. `70%` 时间在你的仓库里做真实改造、写测试、修回归。
3. `20%` 时间读官方文档和源码（Rust Book、Tokio 文档、wgpu/WGSL 规范）。
4. `10%` 时间看书/视频，用来补盲点，不作为主线。

**你要建立的 4 个硬能力**

1. Rust 工程能力：错误建模、并发、模块拆分、测试。
2. WGSL 能力：数据布局对齐、渲染管线、compute shader 安全边界。
3. 调试能力：复现、定位、验证、回归保护。
4. 升级能力：依赖升级和功能迭代不引入回归。

**8 周可执行强化路径（按你当前项目设计）**

1. 第 1-2 周：协作服务稳定性。
2. 任务目标是修 `hycad-collaboration-server/src/server.rs` 的房间生命周期和同步语义，并补集成测试。
3. 验收标准是能稳定复现、修复、回归测试通过，不再出现“创建幽灵房间”或同步类型混乱。
4. 第 3-4 周：Rust 安全与结构化。
5. 任务目标是去掉 `hycad-core/src/renderer.rs` 中的 `unsafe static mut` 计数逻辑，改为安全状态或原子方案。
6. 验收标准是行为不变、编译和测试全绿、代码可解释。
7. 第 5-6 周：WGSL/渲染实战。
8. 任务目标是把 GPU culling 做成闭环，不只是“不可见实例挪出屏幕”，而是可见实例计数和绘制路径一致。
9. 验收标准是可见数量正确、性能指标可观测、无视觉回归。
10. 第 7-8 周：compute 稳定性。
11. 任务目标是给 `hycad-core/src/shaders/tessellation_compute.wgsl` 增加容量保护与降级策略。
12. 验收标准是极端输入不越界、不崩溃、有错误路径测试。

**每个任务固定开发流程（必须执行）**

1. 先写“失败测试”或最小复现脚本。
2. 再写最小修复，不做额外重构。
3. 增加日志和指标，确认根因成立。
4. 跑全量相关测试和性能脚本。
5. 提交前写 5 行复盘：根因、修复点、为什么不会复发。

**AI 使用约束（这是你独立能力提升的关键）**

1. 每个问题先独立思考和动手 `45-90` 分钟。
2. AI 第一轮只允许要“思路/检查清单”，不允许直接要完整代码。
3. AI 给出的代码必须由你手写重构一遍，并能口述每一行作用。
4. 任何 AI 参与的修复都必须有你自己写的回归测试。
5. 如果你无法解释 patch 的原理，这个 patch 不允许进主分支。

**调试能力升级 SOP（你可以直接贴在桌面）**

1. 先定性问题：编译错误、运行时错误、逻辑错误、性能回退。
2. 固定复现步骤，写成 3-5 条可重复脚本。
3. 做假设树，只保留 2-3 个最高概率假设。
4. 每次只改一个变量，避免一次改很多点。
5. 用测试证明“修好”和“没引入新问题”。
6. 记录根因模式，形成你的故障手册。

**升级能力 SOP（依赖与功能）**

1. 每次只升级一个主要依赖或一个功能点。
2. 单独分支、单独 PR。
3. 先看 changelog 的 breaking changes，再改代码。
4. 跑 `cargo check --workspace` + 关键测试 + 性能脚本。
5. 不通过就回滚分支，不把试错带入主线。

**一句话结论**
你不缺“学资源”，你缺“可复用的工程训练闭环”。按上面做 8 周，你的独立开发能力会明显提升，而且能真正掌控 Rust/WGSL 调试和升级。

1. 如果你愿意，我下一步可以直接给你做一个 `LEARNING_EXECUTION_PLAN.md`（按周任务、验收标准、每日打卡模板）。
2. 也可以直接从第 1 个任务开始，我带你按“先测试后修复”的方式完整走一遍

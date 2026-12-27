# 部署浏览器 CAD 到 Cloudflare

Cloudflare Workers Static Assets 分发 `apps/hycad-web-ui/out`，WASM 在浏览器中
执行，部署不运行 Rust 服务。现有 Rust 协同服务器仍需单独部署；这一步不包含
协同服务器迁移或 Supabase 数据库。

## 主线自动发布

`zouyugangIan/zcad` 每次推送到 `main` 都会触发 **hycad** 的 Workers Builds。
在 Cloudflare 控制台进入 **Workers & Pages → hycad → Builds** 查看日志。
发布成功后刷新 [测试站](https://hycad.q276238590.workers.dev/)，
对比 [version.json](https://hycad.q276238590.workers.dev/version.json) 中的
`revision` 和 GitHub 上的提交号。`built_at` 是 UTC 构建时间。

自动发布使用 Cloudflare 已连接的 GitHub 仓库和构建令牌，无需在 GitHub
添加 Cloudflare 密钥。若要重建连接，在 **Settings → Build** 中配置
[Workers Builds](https://developers.cloudflare.com/workers/ci-cd/builds/configuration/)。

| 设置 | 值 |
| --- | --- |
| 生产分支 | `main`，仅构建该分支，包含全部路径 |
| 根目录 | `/` |
| 构建命令 | `./scripts/build-workers-ci.sh` |
| 部署命令 | `./scripts/deploy-cloudflare.sh --skip-build` |
| 构建缓存 | 开启 |

构建脚本使用镜像中的 Node.js 和 Bun，安装固定版本的 Rust、WASM 目标、
wasm-pack、wasm-bindgen 和原生 Binaryen，然后调用本地同一套打包脚本。
本地默认使用 Bun 锁文件指定的同版 Binaryen。升级工具时，同步更新构建脚本里的
版本和官方归档 SHA-256。
发布前会再次校验产物和当前主线提交。落后的构建跳过部署，打包或校验失败时
保留已上线版本。排除临时故障后可在 Builds 中重试最新提交。
回退代码时在 `main` 上推送还原提交。

## 本地打包与手动发布

以下命令在仓库根目录执行。先安装 Bun、Node.js 22.12 或更高版本、
仓库的 Rust 工具链以及 wasm-pack 0.15.0。Wrangler 使用前端锁定版本，
脚本会从 PATH 里找到实际的 Node.js，即使 Bun 的 `node` 兼容入口排在前面。

```bash
./scripts/deploy-cloudflare.sh --dry-run
```

这个命令先打包，再验证 Wrangler 配置。`Cloudflare package:` 表示本地打包完成，
`--dry-run: exiting now.` 表示打包和配置检查通过。第一次运行需要下载依赖、
编译 WASM 并运行 Binaryen 优化。只想本机打开图纸时，使用
[Web 开发入口](../../README.zh-CN.md#快速开始) 可以跳过发布优化。

### 本地预演 Cloudflare

打包完成后启动本地 Wrangler，看到 `Ready on http://127.0.0.1:8787` 即可打开该地址。
本地预演使用本机的 Workers 运行时和静态资源。

```bash
./scripts/wrangler.sh dev --local --ip 127.0.0.1 --port 8787
```

### 发布

本地打包和检查通过后登录 Cloudflare，核对账号，再发布同一产物。

```bash
./scripts/wrangler.sh login
./scripts/wrangler.sh whoami
./scripts/deploy-cloudflare.sh --skip-build
```

Wrangler 部署成功后会显示线上地址和 `Current Version ID:`。

打包脚本使用 LLVM、`opt-level=3`、fat LTO、单 codegen unit 和 `panic=abort`，
并通过固定版本 Binaryen 132.0.0 的 `-O3` 优化 WASM，重新生成引擎及前端。
优化器检查前后 imports/exports 契约一致。发布前校验构建清单、源文件和输出文件，防止发布旧产物。
Wrangler 由前端 `bun.lock` 固定版本。Cloudflare 静态资源的单文件上限是
25 MiB；校验失败时应修复构建，不要上传旧的 `out`。

归档输出到 `artifacts/release/hycad-cloudflare.tar.gz`，同目录的
`hycad-cloudflare.tar.gz.sha256` 用于验证归档完整性。`.cloudflare-build.json`
记录源码、工具链和资源校验值，发布时通过 `.assetsignore` 排除。

需要重新构建并发布时执行 `./scripts/deploy-cloudflare.sh`。只检查本地发布配置：

```bash
./scripts/deploy-cloudflare.sh --skip-build --dry-run
```

如需在其他 CI 手动运行，通过环境变量设置 `CLOUDFLARE_API_TOKEN` 和 `CLOUDFLARE_ACCOUNT_ID`，
然后执行部署脚本。不要将凭据写进配置或归档。首次部署需要账号已启用
`workers.dev` 子域；部署成功后 Wrangler 会输出实际 HTTPS 地址。

`wrangler.jsonc` 使用 Worker 名称 `hycad`。`_redirects` 让根入口继续加载
`index.html`，并保留正式工作区 `/workspace/index.html`，避免相对资源路径变化。
未知资源返回 404。`_headers` 保持本地服务器的跨源隔离与 CSP。带内容指纹的
Vite 资源、引擎分块和图纸字体缓存一年，工作区和清单使用 ETag 重新验证。

工作区就绪后，浏览器后台下载 Noto Sans SC 图纸字体，校验 SHA-256 后重绘图纸文字。
发布校验同时检查字体文件、许可和启动引擎的 8 MiB 压缩下载预算。

发布后确认根入口跳到正式工作区、可以新建图元和打开 DWG 或 DXF，并检查
`/engine/pkg/hycad_app_cloud_bg.wasm` 的响应类型为 `application/wasm`，页面
具有 `Cross-Origin-Opener-Policy: same-origin` 和
`Cross-Origin-Embedder-Policy: require-corp`。

参考：[Cloudflare 静态资源](https://developers.cloudflare.com/workers/static-assets/)、
[本地 Wrangler 预演](https://developers.cloudflare.com/workers/local-development/)、
[HTML 路由](https://developers.cloudflare.com/workers/static-assets/routing/advanced/html-handling/)、
[响应头](https://developers.cloudflare.com/workers/static-assets/headers/)、
[资源限制](https://developers.cloudflare.com/workers/platform/limits/#static-assets)。

## 默认地址连接被关闭时

工作区下载 WASM 时，单个分块超时会重试并从备用地址补下载。分块恢复耗尽时，界面显示「正在下载完整引擎」，加载器继续下载并校验完整 WASM。下载失败后点击「重试加载」会复用已经校验的资源。

若浏览器显示 `ERR_CONNECTION_CLOSED`，先用限时请求检查 TLS/HTTP。2026-11-17 的本机故障发生在 Mihomo fake-IP 路径，保留原域名/SNI 并使用公共 DNS 的真实 IP 后即可返回 200。已仅为 `hycad.q276238590.workers.dev` 配置 fake-IP 排除和经现有代理的单域名 DoH policy，保存于本机 Mihomo Party 受控 DNS 设置，原站无需重新打包或迁移。备份与实际验收见 `artifacts/local/cloudflare-network-fix.json`。

相关设置见 [Mihomo 官方 DNS 文档](https://wiki.metacubex.one/en/config/dns/)。本机代理设置不包含在网站发布包中；其他访问者使用各自的网络连接。

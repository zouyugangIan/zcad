# 部署浏览器 CAD 到 Cloudflare

Cloudflare Workers Static Assets 分发 `apps/hycad-web-ui/out`，WASM 在浏览器中
执行，部署不运行 Rust 服务。现有 Rust 协同服务器仍需单独部署；这一步不包含
协同服务器迁移或 Supabase 数据库。

从仓库内的任意目录整段执行以下命令。登录和部署使用前端依赖锁定的 Wrangler。

```sh
cd "$(git rev-parse --show-toplevel)" &&
  ./scripts/package-cloudflare.sh &&
  bun run --cwd apps/hycad-web-ui wrangler login &&
  ./scripts/deploy-cloudflare.sh --skip-build
```

`Cloudflare package:` 表示本地打包完成。Wrangler 部署成功后会显示线上地址和 `Current Version ID:`。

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

CI 中通过环境变量设置 `CLOUDFLARE_API_TOKEN` 和 `CLOUDFLARE_ACCOUNT_ID`，
然后执行部署脚本。不要将凭据写进配置或归档。首次部署需要账号已启用
`workers.dev` 子域；部署成功后 Wrangler 会输出实际 HTTPS 地址。

`wrangler.jsonc` 使用 Worker 名称 `hycad`。`_redirects` 让根入口继续加载
`index.html`，并保留正式工作区 `/workspace/index.html`，避免相对资源路径变化。
未知资源返回 404。`_headers` 保持本地服务器的跨源隔离与 CSP。带内容指纹的
Vite 资源、引擎分块和图纸字体缓存一年，工作区和清单使用 ETag 重新验证。

工作区就绪后，浏览器后台下载 Noto Sans SC 图纸字体，校验 SHA-256 后重绘图纸文字。
发布校验同时检查字体文件、许可和启动引擎的 8 MiB 压缩下载预算。

发布后确认根入口跳到正式工作区、可以新建图元和打开 DXF，并检查
`/engine/pkg/hycad_app_cloud_bg.wasm` 的响应类型为 `application/wasm`，页面
具有 `Cross-Origin-Opener-Policy: same-origin` 和
`Cross-Origin-Embedder-Policy: require-corp`。

参考：[Cloudflare 静态资源](https://developers.cloudflare.com/workers/static-assets/)、
[HTML 路由](https://developers.cloudflare.com/workers/static-assets/routing/advanced/html-handling/)、
[响应头](https://developers.cloudflare.com/workers/static-assets/headers/)、
[资源限制](https://developers.cloudflare.com/workers/platform/limits/#static-assets)。

## 默认地址连接被关闭时

工作区下载 WASM 时，单个分块超时会重试并从备用地址补下载。分块恢复耗尽时，界面显示「正在下载完整引擎」，加载器继续下载并校验完整 WASM。下载失败后点击「重试加载」会复用已经校验的资源。

若浏览器显示 `ERR_CONNECTION_CLOSED`，先用限时请求检查 TLS/HTTP。2026-11-17 的本机故障发生在 Mihomo fake-IP 路径，保留原域名/SNI 并使用公共 DNS 的真实 IP 后即可返回 200。已仅为 `hycad.q276238590.workers.dev` 配置 fake-IP 排除和经现有代理的单域名 DoH policy，保存于本机 Mihomo Party 受控 DNS 设置，原站无需重新打包或迁移。备份与实际验收见 `artifacts/local/cloudflare-network-fix.json`。

相关设置见 [Mihomo 官方 DNS 文档](https://wiki.metacubex.one/en/config/dns/)。本机代理设置不包含在网站发布包中；其他访问者使用各自的网络连接。

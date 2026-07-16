# HyCAD homelab 部署

这套流程面向单台 Linux x86-64 + systemd 主机。构建在开发机完成，homelab
只接收只读发布包，不需要安装 Rust、LLVM、Bun 或 Node。

## 1. 构建发布包

在仓库根目录执行：

```bash
./scripts/package-homelab.sh
```

产物位于 `artifacts/release/`。默认配置是兼容优先的 x86-64 musl Linux 静态包：

- Rust LLVM 后端；
- `opt-level=3`、fat LTO、单 codegen unit；
- Rust 自带 LLD 静态链接，不依赖目标机 glibc；
- `panic=abort`、去除符号；
- 不使用 `target-cpu=native`，避免开发机 CPU 指令泄漏到 homelab 包；
- Cargo 锁文件和 Bun 锁文件安装。

如果明确知道目标机使用 glibc 2.34 或更高，也可以生成较传统的 GNU/Linux 包；
它使用 Clang + LLD 动态链接：

```bash
HYCAD_TARGET=x86_64-unknown-linux-gnu ./scripts/package-homelab.sh
```

如果已经确认目标 CPU，可通过 `HYCAD_TARGET_CPU=x86-64-v3` 构建。不要在未确认
目标 CPU 支持 AVX2/BMI2 等指令时使用 `native` 或 `x86-64-v3`。

## 2. 首次准备 homelab

目标机需要：Linux x86-64、systemd、`tar`、`sha256sum`，以及 `curl` 或
`wget`。默认 musl 包不依赖 glibc；只有可选 GNU 包要求 glibc 2.34 或更高。
开启 SSH，并确认部署账号可以免交互执行 `sudo`：

```bash
ssh -p 22 user@192.168.1.10 'sudo -n true && uname -m && getconf GNU_LIBC_VERSION'
```

当前这台 `192.168.1.10` 的 22 端口曾返回 `Connection refused`；需要先在
homelab 管理界面启用 SSH，或确认它实际使用的 SSH 端口。

## 3. 一条命令部署

```bash
HYCAD_SSH_PORT=22 ./scripts/deploy-homelab.sh user@192.168.1.10
```

也可以指定包：

```bash
HYCAD_SSH_PORT=2222 ./scripts/deploy-homelab.sh \
  user@192.168.1.10 artifacts/release/hycad-<version>-linux-x86_64-musl.tar.gz
```

部署脚本会执行外层与包内两次 SHA-256 校验，安装到
`/opt/hycad/releases/<release>`，再原子切换 `/opt/hycad/current`。systemd
启动后会访问 `http://127.0.0.1:3100/`；健康检查失败会自动切回上一版本。

局域网访问地址默认为：`http://192.168.1.10:3100/`。

## 4. 日常操作

```bash
sudo systemctl status hycad-web
sudo journalctl -u hycad-web -f
sudo systemctl restart hycad-web
curl -I http://127.0.0.1:3100/
```

配置文件为 `/etc/hycad/hycad-web.env`。修改后执行：

```bash
sudo systemctl restart hycad-web
```

手动回滚：

```bash
sudo ln -sfn /opt/hycad/releases/<旧版本> /opt/hycad/current
sudo systemctl restart hycad-web
```

确认稳定后，可以手工删除 `/opt/hycad/releases/` 下不再需要的旧版本；安装脚本
不会自动删除旧包。

## 5. HTTPS 与反向代理

仅在可信局域网试运行时可以直接暴露 3100。长期运行建议让 Caddy、Nginx 或
Traefik 监听 80/443，把 Web 服务配置改为 `HOST=127.0.0.1`，然后反代到
`127.0.0.1:3100`。反向代理必须保留应用返回的 COOP/COEP/CORP/CSP 响应头。

目标机已经在 80 端口使用 Caddy 时，可以为 HyCAD 增加一个独立局域网域名：

```caddyfile
hycad.home.arpa {
    reverse_proxy 127.0.0.1:3100
}
```

如果 Caddy 本身运行在容器里，`127.0.0.1` 指向的是 Caddy 容器，需要改成宿主机
在该容器网络中的地址。

不要把协作服务的 8080 端口直接暴露到公网：当前服务没有鉴权、速率限制、TLS
和持久化。只用于可信 LAN 测试时，可以显式启用：

```bash
HYCAD_ENABLE_COLLABORATION=1 \
HYCAD_SSH_PORT=22 \
./scripts/deploy-homelab.sh user@192.168.1.10
```

它默认只监听 `127.0.0.1:8080`，需要通过支持 WebSocket 的反向代理访问；服务
重启后房间内容会丢失。

## 6. GitHub 工作流建议

推荐把 GitHub 当作版本和构建入口，但不要从 GitHub 托管 runner 直接连接
`192.168.1.10`（该地址只在局域网可达）。有两种安全做法：

1. 在可信开发机运行本页的打包与部署命令；
2. 在 homelab 安装带 `homelab` 标签的 GitHub self-hosted runner，让它下载
   GitHub Actions 构建出的校验包，再在本机执行 `install-release.sh`。

不要把 SSH 私钥打进仓库或发布包。若以后用 GitHub Actions 自动部署，应把私钥
放进 GitHub Environment secret，限制到受保护分支/标签，并保留人工审批。

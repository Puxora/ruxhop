# 信任边界与本地构建

## 信任与隐私

- 每台设备生成独立身份。Windows 用 DPAPI 保护私钥，Apple 客户端使用系统钥匙串，Linux 用文件权限保护状态目录和私钥。详见 [Linux CLI 数据目录说明](https://github.com/Puxora/ruxhop/blob/main/crates/cli/README.md#数据和权限)。
- 设备中心同步账号、设备名单和权限。收发设备核验对方身份，传输内容采用端到端加密。中继转发密文，运营者可观察设备标识、网络地址、连接时长和流量大小。设备中心和提供网页脚本的主机都属于信任范围。
- 收件文件和未完成的部分文件落盘后，由接收设备的操作系统权限保护。传输历史和设备名单也保存在本机。
- 互联网互传和桌面本机 CLI 控制默认关闭。局域网模式下客户端在本地发现其他设备，登录设备中心的客户端仍会同步设备名单。开启本机 CLI 控制后，命令会复用当前系统用户的设备身份和权限。
- 其他设备收到名单更新后，移除操作才会在该设备生效。离线设备可能在下次同步或缓存授权到期前继续使用原名单。设备中心的离线授权默认最多为 24 小时。

预览版尚未经过独立安全审计，建议先用非敏感文件试传。

## 从源码构建桌面端

需要 Node.js 22.12 或更高版本、稳定版 Rust 和对应平台的 [Tauri 系统依赖](https://v2.tauri.app/start/prerequisites/)。Windows 需要 MSVC C++ Build Tools、Windows SDK 和 WebView2。Git 克隆与 GitHub 自动生成的源码压缩包都需要从源码生成网页模块，首次构建前请先准备下文的 WebAssembly 工具链。

```sh
npm ci
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm run desktop
```

Windows 执行 `npm run package` 生成单文件可执行程序，运行 `npm exec -- tauri build --bundles nsis` 构建 NSIS 安装包。macOS 执行 `npm exec -- tauri build --bundles app` 生成 `target/release/bundle/macos/RuxHop.app`。CI 在目标平台构建并嵌入对应的桌面 CLI。[GitHub Actions](https://github.com/Puxora/ruxhop/blob/main/.github/workflows/verify.yml)

运行前端测试和 Rust 工程检查：

```sh
npm run test:web
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

## 构建网页端

准备支持 `wasm32-unknown-unknown` 的 Clang 和 LLVM 工具链。macOS 的 CI 使用 Homebrew LLVM，通过 `CC_wasm32_unknown_unknown` 和 `AR_wasm32_unknown_unknown` 指定 Clang 和 llvm-ar。开发和构建脚本会在缺少模块时自动生成。修改 `crates/web` 或传输协议后，请先重新生成模块。

```sh
npm run wasm
npm run build
npm run preview
```

把 `dist/` 部署到自己控制的 HTTPS 站点，给 `.wasm` 文件配置 `application/wasm`。构建设备中心之前，用 `node scripts/center-web.mjs` 将网页复制到 `center/web`。应用图标原图位于 `assets/ruxhop.png`，更换后运行 `npm run icons` 更新各端资源。

## 工程划分

| 目录 | 职责 |
| --- | --- |
| `crates/wire`、`crates/core` | 共用协议、配对、设备身份和文件传输 |
| `crates/client`、`crates/cli` | 桌面与 CLI 任务、文件队列和 Linux 服务 |
| `crates/web` | 浏览器传输和 WebAssembly 接口 |
| `src`、`src-tauri` | 桌面与网页界面、桌面原生集成 |
| `center`、`crates/relay`、`deploy/relay` | 设备中心与独立中继部署 |
| `android`、`ios` | 原生移动客户端和系统分享 |

## 验证部署

参照[设备中心指南](https://github.com/Puxora/ruxhop/blob/main/center/README.md)检查服务与中继。浏览器实测使用回环测试中心和专用测试账号。构建 Web 后，通过 `RUXHOP_QA_USER`、`RUXHOP_QA_PASSWORD` 和 `RUXHOP_PORT` 指定参数，再运行 `node --test tests/relay-live.test.mjs`。测试覆盖文件接收、取消、剪贴板互传和连接复用。

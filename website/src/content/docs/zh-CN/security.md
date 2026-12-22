# 数据安全边界与本地构建

RuxHop 坚持把数据流向、密钥保管和信任边界透明地交代清楚。

## 密钥、加密与信任边界

- **本地生成设备密钥**：每台设备在本机生成独立身份密钥。Windows 由当前用户的 **DPAPI** 保护，Apple 平台存入 **系统钥匙串**。设备名称和 IP 永不作为身份凭证，切勿把身份文件复制到其他机器。
- **QUIC 公钥校验与加密**：底层 Iroh 在 QUIC 通道内校验对方公钥并对传输内容全程加密；配对核对数字由该连接的 TLS 导出材料生成。
- **不托管云端文件**：设备中心仅管理账号、名单同步和授权撤销，文件主体不经过设备中心 API。
- **局域网与互联网边界**：未开启「互联网互传」时仅在局域网工作，不启用 Iroh 公共查址或中继；桌面通过 IPv4 组播（UDP 31491）发现本地设备。
- **中继隐私说明**：中继仅转发端到端密文，但中继运营方仍可观测到设备标识、网络地址、连接时长与加密流量大小。对隐私高度敏感的环境建议使用带自建中继的私有设备中心。
- **撤销生效时机**：移除成员在其他设备同步最新名单后生效；离线设备在同步前或缓存授权有效期内（默认 24 小时）可能沿用旧名单。

> 当前为 `0.5.4` 预览版，尚未经过独立第三方安全审计，建议先使用非敏感测试文件验证你的网络环境。

## 从源码本地构建

构建桌面端需 **Node.js 22.12+**、稳定版 **Rust** 以及对应平台的 Tauri 系统依赖（Windows 需 MSVC Build Tools、Windows SDK 与 WebView2）。

```sh
# 安装依赖并启动桌面开发模式
npm ci
npm run desktop
```

打包正式桌面可执行文件并运行全量检查：

```sh
npm run package
npm run test:web
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

### 构建网页端与 WebAssembly

修改 `crates/web` 或通信协议后，使用 Clang / LLVM 工具链重新生成 WASM 模块：

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm run wasm
npm run build
```

部署 `dist/` 目录到自控 HTTPS 静态站点时，请为 `.wasm` 文件配置 `Content-Type: application/wasm`。

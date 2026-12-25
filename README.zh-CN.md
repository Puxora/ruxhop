<div align="center">
  <img src="public/app-192.png" width="80" height="80" alt="">
  <h1>RuxHop</h1>
  <p><strong>在电脑、手机和 Linux 服务器之间互传文件。</strong></p>
  <p>
    <a href="https://ruxhop.com">官网</a> ·
    <a href="#功能概览">功能概览</a> ·
    <a href="https://github.com/Puxora/ruxhop/releases/latest">下载安装</a> ·
    <a href="https://app.ruxhop.com">网页版</a> ·
    <a href="website/src/content/docs/zh-CN/getting-started.md">快速入门</a> ·
    <a href="README.md">English</a>
  </p>
  <p><a href="LICENSE.zh-CN.md">AGPL-3.0 许可证</a></p>
</div>

<p align="center">
  <img src="docs/media/ruxhop-demo-zh.gif" width="820" alt="RuxHop 桌面端动态演示：连接码配对、设备列表、文件直传进度与剪贴板互传">
  <br>
  <sub>RuxHop 动态演示，展示配对连接、设备列表、传输进度与剪贴板同步（示例设备和文件）。</sub>
</p>

## 功能概览

- **文件与文件夹互传。** 将文件或文件夹拖到桌面端即可批量发送，并查看每项传输的进度。原生客户端重新向同一设备发送同一文件时，可尝试断点续传，并在完成后校验文件完整性。
- **剪贴板互传。** 在支持的客户端间发送复制的文字和图片，例如把手机上复制的链接发到电脑。
- **本地设备组。** 在同一局域网用 9 位连接码、完整邀请或在支持的客户端扫码配对，将设备加入同一个设备组。
- **跨网络互传。** 常用设备登录同一个设备中心即可同步设备名单。传输优先直连，必要时可走中继。桌面端可查看实际线路和延迟。
- **网页访客。** 打开支持网页加入的邀请，即可在浏览器里与发出邀请的设备一对一收发文件。
- **收件确认与自动收件。** 桌面端默认由接收方确认收件，也可以对自己控制的设备逐台开启自动收件。
- **命令行和 Agent Skill。** 在 Linux 终端发送文件，让服务器在后台接收。Windows 和 macOS 桌面端也提供本机 CLI，兼容的 Agent 可以通过 Skill 调用传输命令。[命令行与 Agent 指南](website/src/content/docs/zh-CN/cli-and-agent.md)
- **私有自建。** 可部署自己的设备中心与中继。[自建部署指南](center/README.md)

## 下载

在 [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest) 选择对应的下载包。

| 平台 | 使用方式 |
| --- | --- |
| Windows x64 | 选择 NSIS 安装版（`setup.exe`）或绿色版（`portable.exe`）。系统需要 WebView2。 |
| macOS | 按芯片选择 Apple（`arm64`）或 Intel（`x64`）的 DMG，打开后将 RuxHop 拖到「应用程序」。旧版本提供 ZIP。 |
| Linux x86_64 或 ARM64 | 使用下方命令安装，或手动下载对应的 CLI 压缩包和 SHA-256 校验文件。 |
| Android | 从发布页下载已签名的 ARM64 APK，适用于 Android 8.0 及以上。源码构建见 [Android 指南](android/README.md)。 |
| iPhone | 使用 Xcode 构建并签名后安装到自己的设备。详见 [iPhone 指南](ios/README.md)。 |
| 网页 / PWA | 打开[网页版](https://app.ruxhop.com)登录设备中心，或使用支持网页加入的邀请。 |

Windows 预览包未做 Authenticode 签名。macOS 预览包使用 ad hoc 签名。

自 v0.5.7 起，Android 发布包使用 RuxHop 的签名密钥。v0.5.6 调试包签名不同，Android 会拒绝覆盖安装。

### 安装 Linux CLI

安装脚本会从 GitHub 下载对应架构的压缩包，校验后将 `ruxhop` 安装到 `~/.local/bin`。

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

运行 `ruxhop --version` 验证安装。若已有后台收件服务，等在途任务结束后执行 `ruxhop restart` 加载新版。详见 [Linux CLI 指南](crates/cli/README.md)。

## 发送第一个文件

1. 在处于同一局域网的两台设备上打开 RuxHop。第一台创建设备组，再打开**添加设备**。
2. 另一台输入 **9 位连接码**、粘贴完整邀请，或在支持扫码的客户端里扫描二维码。Linux 上用 `ruxhop group invite` 显示邀请，新设备用 `ruxhop group join` 加入。
3. 对照两台设备显示的核对数字，一致后批准。接着选中接收方并选择文件。默认由接收方确认收件。

常用设备跨网络使用时，可登录同一个设备中心，并按需开启「互联网互传」。设备中心同步账号、设备名单和权限。传输时收发双方都需要在线。详见[私有设备中心指南](center/README.md)。

## 文档

| 主题 | 指南 |
| --- | --- |
| 日常使用 | [快速入门](website/src/content/docs/zh-CN/getting-started.md) · [客户端、网页互传与线路诊断](website/src/content/docs/zh-CN/clients.md) |
| 命令行与 Agent | [Linux CLI](crates/cli/README.md) · [桌面 CLI 与 Agent Skill](website/src/content/docs/zh-CN/cli-and-agent.md) |
| 自建部署 | [私有设备中心](center/README.md) · [共享中继池](center/POOL.md) · [接入共享节点](center/POOL.md#贡献一个节点) |
| 构建与验证 | [信任边界与本地构建](website/src/content/docs/zh-CN/security.md) · [Android](android/README.md) · [iPhone](ios/README.md) |

欢迎通过 [GitHub Issues](https://github.com/Puxora/ruxhop/issues) 报告问题或反馈建议。

## 许可证

RuxHop 自有的软件和文档按 [AGPL-3.0-only](LICENSE) 授权，详见[中文许可说明](LICENSE.zh-CN.md)。已发布的安装包适用对应版本的许可条款，例如 [v0.5.12](https://github.com/Puxora/ruxhop/blob/v0.5.12/LICENSE.zh-CN.md)。

## 致谢

RuxHop 使用 Iroh 建立设备间的点对点连接，并支持通过中继传输。感谢 N0 团队与 Iroh 贡献者。Iroh 的 MIT 和 Apache 2.0 许可可任选其一。[Iroh 项目与许可](https://github.com/n0-computer/iroh#license)

感谢 [LINUX DO](https://linux.do/) 社区，以及所有为 RuxHop 贡献代码、参与测试、反馈问题和提出建议的朋友。

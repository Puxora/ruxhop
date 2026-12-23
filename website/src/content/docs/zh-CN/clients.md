# 桌面端、网页端与线路诊断

## 客户端支持矩阵

| 客户端 | 核心能力 | 运行条件 |
| :--- | :--- | :--- |
| **Windows 桌面** | 持久设备组、拖放、文件夹、托盘、内置 CLI 与 Agent Skill | Windows x64 和 WebView2。[发布页](https://github.com/Puxora/ruxhop/releases/latest)提供安装版和绿色版。 |
| **macOS 桌面** | 密钥存入钥匙串，内置 `~/.local/bin/ruxhop` CLI 与 Agent Skill | [发布页](https://github.com/Puxora/ruxhop/releases/latest)提供 Apple 芯片和 Intel 两种 DMG。打开后将 RuxHop 拖到「应用程序」。 |
| **Linux CLI** | 设备中心、本地组、前台/后台收件、交互历史、JSON 自动化输出 | Linux x86_64 或 ARM64 |
| **iPhone** | 账号登录、扫码授权、本地配对、剪贴板、系统「照片/文件」分享扩展 | iOS 16+，需 Xcode 自签构建 |
| **Android** | 登录设备中心、本地配对、剪贴板与系统分享 | Android 8.0 及以上。[发布页](https://github.com/Puxora/ruxhop/releases/latest)提供已签名的 ARM64 APK。也可以[从源码构建](https://github.com/Puxora/ruxhop/blob/main/android/README.md)。 |
| **网页 / PWA** | 登录设备中心、扫码授权、使用受支持的临时访客邀请 | 支持 WebAssembly 且可联网的现代浏览器 |

## macOS 安装常见问题

### 怎样从启动台或系统应用列表打开 RuxHop？

在[官网](https://ruxhop.com/download)选择对应芯片的 DMG。打开磁盘映像，将里面的 `RuxHop.app` 拖到「应用程序」，之后可以从启动台或系统应用列表找到 RuxHop。早期 ZIP 包解压后，也可以将 `RuxHop.app` 移到「应用程序」。

### 为什么 macOS 提示无法验证 RuxHop？

macOS 预览包使用 ad hoc 签名，首次打开时 Gatekeeper 可能提示无法验证。可以使用[发布页](https://github.com/Puxora/ruxhop/releases/latest)同版本的 SHA-256 清单核对下载文件的完整性。Apple 对发布者身份和公证状态的校验依赖 Developer ID 签名与公证。[Apple 公证说明](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

## 桌面端托盘与自动收件

- 桌面端关闭窗口后默认最小化到系统托盘继续保持在线；**彻底退出应用会中断进行中的传输**，如需退出请右键托盘菜单。
- 接收目录默认位于系统下载目录下的 `RuxHop` 文件夹，可在 **设置 → 接收目录** 直接打开。
- 如需免确认自动接收，在目标设备行点击 `⋯`，**仅对自己控制的设备单独开启自动收件**。

## 网页互传

登录与对端相同的设备中心，或打开支持的临时邀请。临时访客只与批准它的设备互传。中心指定私有中继时，使用已登记的设备。

在原生客户端开启「互联网互传」，收件时保持浏览器在前台。网页单个文件上限为 96 MiB，最多暂存 100 个文件且总量为 288 MiB。请在关闭网页前保存已收文件。「记住这台设备」可在刷新后恢复浏览器身份，清除站点数据会移除该身份。

## 查看实时连接线路

在设备旁点击 `⋯` 展开 **连接详情**，查看选中的传输路径、往返延迟（RTT）和累计流量。在线状态与线路选择分别显示，网页会在建立传输连接后更新线路。

- **局域网直连**：基于当前直连地址与本机网卡网段自动识别，延迟通常在毫秒级。
- **虚拟网络直连**：自动识别常见虚拟网卡（如内网组网虚拟接口）并单独标注。
- **P2P 直连** — 使用其他 IP 路径直接连到对方，无法仅凭此标签判断是否经过公网。
- **自建加密中继**：选中路径与设备中心指定的私有中继一致；公共中继和未知归属中继会分别清晰标注。

流量统计包含协议开销和同一连接上的其他传输。连接重建时重新计数。

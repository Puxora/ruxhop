# RuxHop Android

[English](README.en-US.md) · [AGPL-3.0 许可证](../LICENSE.zh-CN.md)

原生 Android 客户端使用 Kotlin 和 Jetpack Compose。首页、设备、剪贴板、传输及设置沿用 iOS 的视觉和操作流程。

- `app` 按页面组织 Compose 界面。数据层维护设备中心、传输任务及应用状态，系统适配层负责文件选择、分享、剪贴板和通知。
- `native` 提供 JNI 接口。设备身份、配对、授权、直连、中继和文件传输走仓库共用的 Rust 内核。
- 中英文文案位于 Android 字符串资源中，视觉样式集中在 Compose 主题。

## 下载发布包

ARM64 发布包支持 Android 8.0（API 26）及以上。从 v0.5.7 起，GitHub Actions 使用 RuxHop 的发布密钥签 APK。v0.5.6 调试包签名不同，Android 会拒绝覆盖安装。[RuxHop 发布页](https://github.com/Puxora/ruxhop/releases/latest)

## 构建调试包

准备 JDK 17、Android SDK 36、Build Tools 35.0.0、NDK 28.2.13676358 和 Rust 工具链。在 Windows PowerShell 中配置当前会话的构建环境后，从本目录运行以下命令。

```powershell
# 将 SDK 路径替换为本机安装目录
$env:ANDROID_HOME = 'C:\Android\Sdk'
$env:ANDROID_NDK_HOME = Join-Path $env:ANDROID_HOME 'ndk\28.2.13676358'
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked --version 4.1.2
.\gradlew.bat :app:assembleDebug
```

APK 位于 `app/build/outputs/apk/debug/app-debug.apk`，使用 Gradle 的调试签名。用 x86-64 模拟器验证时，先安装 Rust 的 `x86_64-linux-android` 目标，再运行 `.\gradlew.bat -PruxhopAbis=x86_64 :app:assembleDebug`。

## 内测项目

1. 用正式或自建中心登录，核对新增设备和现有设备都能看到彼此。另测用局域网配对码加入本地组。
2. 在 Android 与桌面之间双向发送文件。从手机文件管理器或相册分享多项到 RuxHop，确认待选设备、传输进度、拒收、取消和收件导出。
3. 主动同步一段文字和一张图片，在接收端复制剪贴板内容。
4. 允许通知后发起传输，确认系统通知随传输完成清理。

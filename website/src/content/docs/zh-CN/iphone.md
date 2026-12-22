# iPhone 自签与分享扩展

RuxHop iOS 工程包含主应用 **RuxHop** 与系统分享扩展 **RuxHopShare**，两者共享同一把系统钥匙串访问组，原生支持从「照片」和「文件」中直接发送内容给电脑或 Linux 服务器。

## 在 Mac 上生成 Xcode 工程

需要完整版 Xcode、Command Line Tools、Homebrew 与稳定版 Rust。在仓库根目录运行：

```sh
brew install xcodegen
bash ios/build.sh device
open ios/RuxHop.xcodeproj
```

如仅需在 Apple Silicon 模拟器免签名验证，可运行：

```sh
bash ios/build.sh simulator
```

## 签名与钥匙串配置

1. 在 Xcode Build Settings 中将 `ROOT_BUNDLE_ID` 修改为唯一的反向域名（如 `com.example.myruxhop`），长期使用建议同步修改 `ios/project.yml`。
2. 在主应用与扩展两个 Target 的 **Signing & Capabilities** 下选择同一个 Team，扩展的 Bundle ID 保持在主应用后追加 `.share`。
3. 检查两者的 **Keychain Sharing** 是否一致包含 `$(AppIdentifierPrefix)$(ROOT_BUNDLE_ID)` 访问组。
4. 连接 iPhone 并开启开发者模式后选择真机运行（免费个人团队描述文件有效期为 7 天，到期重新构建即可）。

## 使用方式

- **设备中心模式**：首次启动或设置页点击 **登录设备中心**，输入 HTTPS 地址登录或直接扫描桌面端生成的一次性登录授权二维码。
- **本地设备组模式**：在桌面端点击「添加设备」，iPhone 主应用扫码或粘贴完整邀请，核对六位数字批准即可。
- **系统分享发送**：在「照片」或「文件」中点击系统分享，选择 RuxHop 即可一次发送最多 30 个附件。请保持分享弹窗打开直至传输完成。
- **反向接收**：接收来自电脑或服务器的文件时，请保持 iPhone 主应用在前台，收到后可直接保存至相册或导出到「文件」。

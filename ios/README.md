# iPhone 自签与实机验证

[English](README.en-US.md) · [AGPL-3.0 许可证](../LICENSE.zh-CN.md)

工程包含主应用 RuxHop 和系统分享扩展 RuxHopShare。主应用负责设备组、扫码和接收，扩展允许从「照片」或「文件」选择接收设备。两个目标共享同一个钥匙串访问组，不需要额外的 App Groups 容器。

## 在 Mac 上生成工程

使用 Xcode 完整版、Command Line Tools、Homebrew 和通过 rustup 管理的稳定 Rust。先打开 Xcode 完成初始设置并登录自己的 Apple 账户。在仓库根目录执行以下命令。

```sh
brew install xcodegen
bash ios/build.sh device
open ios/RuxHop.xcodeproj
```

脚本会为 arm64 iPhone 构建 Rust 静态库并调用 XcodeGen，最低版本为 iOS 16。修改 Rust 代码后请重新执行构建脚本。Apple Silicon 模拟器可用 `bash ios/build.sh simulator` 进行免签名构建验证。

1. 在 Xcode 的项目 Build Settings 将 `ROOT_BUNDLE_ID` 换成唯一的反向域名，例如 `com.example.myruxhop`。重新生成工程时会覆盖 Xcode 内手动设置，长期使用可修改 `project.yml`。
2. 在两个 Target 的 Signing & Capabilities 选择同一个 Personal Team，启用自动管理签名。扩展的 Bundle ID 应在主应用标识末尾加 `.share`。
3. 检查两个 Target 的 Keychain Sharing。两者都应包含 `$(AppIdentifierPrefix)$(ROOT_BUNDLE_ID)` 对应的同一访问组。遇到钥匙串权限错误时先检查签名和前缀。
4. 连接并信任 iPhone，按系统提示开启开发者模式。选择 RuxHop scheme 和真机，点击 Run。免费私人团队的描述文件有效期为七天，过期后需重新构建安装。[Apple 账户说明](https://developer.apple.com/cn/help/account/basics/about-your-developer-account/)和[钥匙串共享说明](https://developer.apple.com/documentation/security/sharing-access-to-keychain-items-among-a-collection-of-apps/)。

## 使用设备中心

先升级自建中心以支持手机类型。在首次启动页、空设备列表或设置中选择「登录设备中心」。填写中心的 HTTPS 地址（保留非标准端口），使用账号密码，或扫描其他已登录设备生成的登录授权码。请核对二维码中的站点后再点登录。应用使用钥匙串保存本机身份并向分享扩展提供当前有效的名单，密码只用于本次登录。退出账号后恢复原有本地设备组。

跨网和网页互传请启用「互联网互传」。在设备详情中查看选中线路和流量。剪贴板入口支持主动发送文字或图片，接收后可手动复制。主应用的「已接收」列表可在系统分享之外将图片、视频保存到相册或将文件导出到指定位置。

## 使用本地设备组传照片

1. 推荐在桌面创建私人设备组，点「添加设备」。先让两台设备处于同一个可互访的 Wi-Fi。
2. 打开 iPhone 主应用，允许本地网络访问。输入或粘贴发码设备的 9 位连接码，也可扫描邀请二维码。配对时核对两端显示的数字，再由发码设备批准。
3. 在手机确认桌面设备已出现，再打开「照片」，选择一张图片并点系统分享。首次使用可在应用列表中的「更多」查找 RuxHop。
4. 在分享扩展中点目标设备，桌面确认接收。请保持分享窗口打开直至完成。扩展支持一次选择最多 30 个附件，向原生设备并行发送最多两个文件，向浏览器逐个发送。出错时可以重试剩余文件。
5. 反向传输时保持 iPhone 主应用在前台，确认接收后可在收件区分享或从「文件」访问。跨网测试时先在手机和电脑上都启用互联网互传，再将手机切换到蜂窝网络。

## 已知边界

- 分享扩展读取系统提供的文件表示，具体格式可能随「照片」的共享选项变化。长视频和超大文件可能超过系统给扩展的内存和时间预算。
- 终止扩展或系统中断时，临时目录由应用沙盒及系统管理。常规完成或取消时会清理本次暂存文件。
- 本地组的分享扩展使用主应用保存的签名名单。登录设备中心后，扩展展示收件人前会核对当前账号授权。缓存过期时先打开主应用同步名单。iPhone 熄屏或应用进入后台可能导致传输中断。
- GitHub Actions 校验 Apple Silicon 模拟器构建。真机自动签名、权限弹窗和「照片」分享流程请用 iPhone 验证。

# RuxHop

[简体中文](README.zh-CN.md) · [Downloads](https://github.com/Puxora/ruxhop/releases/latest) · [Open web app](https://app.ruxhop.com)

<img align="right" src="public/app-192.png" width="84" alt="RuxHop logo">

**Files in a hop.** Send files and folders between your own computers, phones, and Linux servers. Supported clients also share clipboard content. RuxHop connects devices directly when possible and supports relays for transfers across networks.

RuxHop is a free public preview. The source is available for review, and the [preview terms](LICENSE) cover personal use, internal evaluation, and private self-hosting. Commercial relay hosting, paid membership services, and paid distribution of modified builds require separate authorization.

## Download

Choose assets from [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest).

| Platform | Getting started |
| --- | --- |
| Windows x64 | Choose the NSIS installer (`setup.exe`) or the portable executable (`portable.exe`). Windows requires WebView2. |
| macOS | Choose Apple Silicon (`arm64`) or Intel (`x64`) and extract the ZIP. |
| Linux x86_64 or ARM64 | Use the quick installer below or download the matching CLI archive and SHA-256 file. |
| Android | Build a debug APK using the [Android guide](android/README.en-US.md). |
| iPhone | Build and sign for your device in Xcode. See the [iPhone guide](ios/README.en-US.md). |
| Web / PWA | Open the [web app](https://app.ruxhop.com) for device-center sign-in or a supported browser invitation. |

Windows preview executables are unsigned. The macOS preview bundles use ad hoc signing.

### Install the Linux CLI

The script downloads the archive for your CPU from GitHub, verifies its checksum, and puts `ruxhop` in `~/.local/bin` by default.

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

Run `ruxhop --version` to check the install. If you already run a background receiver, finish any active transfers and run `ruxhop restart` to load the new binary. See the [Linux CLI guide](crates/cli/README.en-US.md).

## Send your first file

1. Open RuxHop on two devices on the same local network. Create a **local device group** on the first device and open **Add device**.
2. On the second device, enter the **9-digit connection code**, paste the full invitation, or scan the QR code in a client with a scanner. On Linux use `ruxhop group invite` to show the invitation and `ruxhop group join` on the joining device.
3. Check that the verification digits shown on both devices match. Approve the request, then choose the recipient and select a file. The recipient confirms incoming files by default.

For devices you use across networks, sign in to the same device center and enable Internet Transfer on the clients as needed. A device center synchronizes accounts, device lists, and permissions. The sender and receiver stay online while files transfer. See the [private device center guide](center/README.en-US.md).

## Documentation

| Topic | Guide |
| --- | --- |
| Everyday use | [Quick start](website/src/content/docs/en-US/getting-started.md) · [Clients, browser transfers, and route details](website/src/content/docs/en-US/clients.md) |
| Terminal and agent use | [Linux CLI](crates/cli/README.en-US.md) · [Desktop CLI and Agent Skill](website/src/content/docs/en-US/cli-and-agent.md) |
| Self-hosting | [Private device center](center/README.en-US.md) · [Shared relay pool](center/POOL.en-US.md) |
| Building and testing | [Trust boundaries and build instructions](website/src/content/docs/en-US/security.md) · [Android](android/README.en-US.md) · [iPhone](ios/README.en-US.md) |

Report bugs and share feedback through [GitHub Issues](https://github.com/Puxora/ruxhop/issues). See the [RuxHop public preview terms](LICENSE) for the scope of the free preview and commercial authorization.

<div align="center">
  <img src="public/app-192.png" width="80" height="80" alt="">
  <h1>RuxHop</h1>
  <p><strong>Send files between your computers, phones, and Linux servers.</strong></p>
  <p>
    <a href="https://ruxhop.com">Website</a> ·
    <a href="#features">Features</a> ·
    <a href="https://github.com/Puxora/ruxhop/releases/latest">Downloads</a> ·
    <a href="https://app.ruxhop.com">Web app</a> ·
    <a href="website/src/content/docs/en-US/getting-started.md">Quick start</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
  <p><a href="LICENSE">AGPL-3.0 license</a></p>
</div>

<p align="center">
  <img src="docs/media/ruxhop-demo-en.gif" width="820" alt="RuxHop animated preview showing device pairing, paired devices, file transfer progress, and clipboard sync">
  <br>
  <sub>RuxHop interactive demo showing pairing, paired devices, live transfer progress, and clipboard sync with sample devices and files.</sub>
</p>

## Features

- **File and folder transfers.** Drop files and folders into the desktop app to send them in a batch and follow their progress. When you resend the same file to the same device, native clients can attempt to resume the transfer and check the completed file's integrity.
- **Clipboard sharing.** Send copied text and images between supported clients, for example to move a link from your phone to your computer.
- **Local device groups.** Pair devices on the same local network with a 9-digit connection code, a full invitation, or a QR code on a client with a scanner.
- **Transfers across networks.** Sign in to the same device center to sync your device list. RuxHop prefers a direct connection and can use a relay when needed. The desktop app shows the selected route and its latency.
- **Browser guest transfers.** Open an invitation that supports web guests to send and receive files with the device that invited you.
- **Receive controls.** The desktop app asks for your approval before receiving a file by default. You can enable auto-receive for individual devices you control.
- **CLI and Agent Skill.** Send files from a Linux terminal and receive them in the background on a server. The Windows and macOS desktop apps also include a local CLI. The Agent Skill lets supported agents use these commands. [CLI and Agent guide](website/src/content/docs/en-US/cli-and-agent.md)
- **Private self-hosting.** Run your own device center and relay. [Deployment guide](center/README.en-US.md)

## Download

Choose assets from [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest).

| Platform | Getting started |
| --- | --- |
| Windows x64 | Choose the NSIS installer (`setup.exe`) or the portable executable (`portable.exe`). Windows requires WebView2. |
| macOS | Choose Apple Silicon (`arm64`) or Intel (`x64`), open the DMG, and drag RuxHop to Applications. Older releases offer ZIP bundles. |
| Linux x86_64 or ARM64 | Use the quick installer below or download the matching CLI archive and SHA-256 file. |
| Android | Download the signed ARM64 APK from Releases for Android 8.0 or later. See the [Android guide](android/README.en-US.md) to build from source. |
| iPhone | Build and sign for your device in Xcode. See the [iPhone guide](ios/README.en-US.md). |
| Web / PWA | Open the [web app](https://app.ruxhop.com) for device-center sign-in or a supported browser invitation. |

Windows preview executables are unsigned. macOS previews are ad hoc signed.

Android release APKs use the RuxHop signing key from v0.5.7 onward. Android blocks in-place upgrades from the v0.5.6 debug APK because its signing key differs.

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
| Self-hosting | [Private device center](center/README.en-US.md) · [Shared relay pool](center/POOL.en-US.md) · [Contribute a relay](center/POOL.en-US.md#contribute-a-relay) |
| Building and testing | [Trust boundaries and build instructions](website/src/content/docs/en-US/security.md) · [Android](android/README.en-US.md) · [iPhone](ios/README.en-US.md) |

Report bugs and share feedback through [GitHub Issues](https://github.com/Puxora/ruxhop/issues).

## License

RuxHop's own software and documentation in this revision are licensed under the GNU Affero General Public License, version 3 only ([AGPL-3.0-only](LICENSE)). Third-party materials retain their own licenses.

For a released build, see the license at its Git tag, such as [v0.5.12](https://github.com/Puxora/ruxhop/blob/v0.5.12/LICENSE).

## Acknowledgments

RuxHop uses Iroh for peer-to-peer connections and relay transport. Thanks to N0 and the Iroh contributors. Iroh is available under either the MIT or Apache 2.0 license. [Iroh project and licenses](https://github.com/n0-computer/iroh#license)

Special thanks to the [LINUX DO](https://linux.do/) community and everyone who contributes code, tests RuxHop, reports issues, and shares feedback.

# Desktop, Web & Route Diagnostics

## Supported Endpoints

| Endpoint | Capabilities | Requirements |
| :--- | :--- | :--- |
| **Windows desktop** | Persistent group, drag & drop, folders, tray, bundled CLI and Agent Skill | Windows x64 with WebView2. Installer and portable EXE on [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest). |
| **macOS desktop** | Keychain storage, bundled `~/.local/bin/ruxhop` CLI and Agent Skill | Get the Apple Silicon or Intel DMG from [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest) and drag RuxHop to Applications. |
| **Linux CLI** | Device center, local group, foreground/daemon receive, interactive history, JSON output | Linux x86_64 or ARM64 |
| **iPhone** | Center sign-in, QR grant, local pairing, clipboard, Photos & Files Share Extension | iOS 16+, Xcode self-sign |
| **Android** | Center sign-in, local pairing, clipboard, and sharing from other apps | Android 8.0 or later. Download the ARM64 preview APK from [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest) or [build from source](https://github.com/Puxora/ruxhop/blob/main/android/README.en-US.md). |
| **Web / PWA** | Center sign-in, QR sign-in, and supported temporary guest transfers | A modern browser with WebAssembly and internet access |

## macOS Installation FAQ

### How do I find RuxHop in Launchpad or the system app list?

Choose the DMG for your processor on the [download page](https://ruxhop.com/download). Open the disk image and drag `RuxHop.app` to Applications. You can then find RuxHop in Launchpad or the system app list. For older ZIP downloads, extract the archive and move `RuxHop.app` to Applications.

### Why does macOS say it cannot verify RuxHop?

The macOS preview uses an ad hoc signature, so Gatekeeper may show a verification alert on first launch. Use the matching SHA-256 manifest on the [release page](https://github.com/Puxora/ruxhop/releases/latest) to verify the integrity of your download. Apple verifies the developer's identity and notarization status using Developer ID signing and notarization. [Apple's notarization guide](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

## Desktop Tray & Auto-Receive

- Closing the desktop window minimizes RuxHop to the system tray so transfers remain active. Exiting from the tray menu stops ongoing transfers.
- Incoming files are saved under your Downloads `RuxHop` folder.
- Open it from **Settings → Receive Directory**. Open `⋯` on a trusted device to enable automatic acceptance for that device.

## Browser transfers

Sign in to the same device center as the other device, or open a supported temporary invitation. Temporary guests exchange files with the approving device only. A private relay configured by the center requires registered devices.

Turn on Internet Transfer on the native client and keep the browser in the foreground during receipt. The browser accepts up to 96 MiB per file and keeps up to 100 files or 288 MiB ready to save. Save the received files before closing the page. **Remember This Device** keeps the browser identity across reloads. Clearing site data clears that identity.

## Live Route Diagnostics

Open `⋯` → **Connection Details** on a device to inspect the active route, round-trip latency, and traffic. Online status is separate from route selection. The browser shows route information after it connects for a transfer.

- **LAN Direct**: Automatically detected when the active path shares a local network interface subnet.
- **Virtual LAN Direct**: Virtual mesh adapters are distinguished separately.
- **P2P Direct**: A direct connection on another IP path. The label alone does not identify whether the path crosses the public internet.
- **Self-Hosted Encrypted Relay**: Matches the private relay configured by your device center. Public or external relays are labeled explicitly.

Traffic counters include protocol overhead and other transfers on the same connection. They reset when the connection is rebuilt.

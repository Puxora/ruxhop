# Desktop, Web & Route Diagnostics

## Supported Endpoints

| Endpoint | Capabilities | Requirements |
| :--- | :--- | :--- |
| **Windows Desktop** | Persistent group, drag & drop, folders, tray residency, bundled CLI & Agent Skill | Windows x64 + WebView2 Runtime |
| **macOS Desktop** | Shared Tauri 2 desktop app, Keychain storage, bundled `~/.local/bin/ruxhop` CLI | Build on macOS or preview bundle |
| **Linux CLI** | Device center, local group, foreground/daemon receive, interactive history, JSON output | Linux x86_64 or ARM64 |
| **iPhone** | Center sign-in, QR grant, local pairing, clipboard, Photos & Files Share Extension | iOS 16+, Xcode self-sign |
| **Web / PWA** | Center sign-in, QR grant, anonymous temporary guest transfers | Modern browser + WebAssembly |

## Desktop Tray & Auto-Receive

- Closing the desktop window minimizes RuxHop to the system tray so transfers remain active. Exiting from the tray menu stops ongoing transfers.
- Incoming files are saved under your Downloads `RuxHop` folder.
- Enable per-device auto-receive via `⋯` only for devices you personally control.

## Live Route Diagnostics

Open `⋯` → **Connection Details** on any device to inspect the active QUIC route, RTT latency, and cumulative traffic:

- **LAN Direct**: Automatically detected when the active path shares a local network interface subnet.
- **Virtual LAN Direct**: Virtual mesh adapters are distinguished separately.
- **P2P Direct**: Direct peer-to-peer connection bypassing relay bandwidth caps.
- **Self-Hosted Encrypted Relay**: Matches the private relay configured by your device center. Public or external relays are labeled explicitly.

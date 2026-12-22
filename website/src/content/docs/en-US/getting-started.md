# Quick Start & Core Concepts

**RuxHop** (*Files in a hop.*) connects your laptops, phones, Linux servers, and browsers into one private transfer mesh. Pick a target device and send files or folders directly over Rust and Iroh QUIC.

> Desktop runs on Tauri 2 + Vue 3, iPhone uses SwiftUI + Share Extension, Linux CLI ships as a static Rust binary, and browser clients run Iroh over WebAssembly.

## Three Operating Modes

| Mode | Server Required | Best For |
| :--- | :--- | :--- |
| **Local Group** | None | Zero-config LAN transfers signed and managed by your primary computer |
| **Private Device Center** | Self-hosted Docker | Multi-device roster sync, remote grants, and revocation across networks |
| **Web Guest** | No install | One-time browser transfers for temporary devices with automatic expiry |

## Pair Locally in 3 Minutes

1. Launch RuxHop on Windows, name the computer, and click **Create My Device Group**.
2. Click **Add Device** on the admin machine. On the second device choose **Join Existing Group** using the 6-digit LAN pairing code, full invite string, or QR scan on iPhone.
3. **Verify that the pairing confirmation digits match on both devices before approving.** Invites expire in 5 minutes and are single-use.
4. Drag files or folders onto the window (or click Send next to any device). Recipients confirm incoming files by default.

## Transfer Capabilities

- **Batching**: Up to 500 items per batch with sequential delivery, cancel, and retry controls.
- **Folders**: Automatically packaged into a ZIP stream; recipients never auto-extract or overwrite existing filenames.
- **Resume & Integrity**: Resending an interrupted file resumes from partial length and verifies **SHA-256** on completion.
- **File Ceiling**: Native clients support up to **128 GiB** per file; browser clients support up to **96 MiB** per file (up to 100 queued files / 288 MiB total).

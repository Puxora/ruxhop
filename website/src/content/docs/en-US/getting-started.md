# Quick Start & Core Concepts

RuxHop sends files and folders between your computers, phones, Linux servers, and browsers. Start with two devices on the same local network, or sign in to the same device center to use your devices across networks.

## Three Operating Modes

| Mode | Server Required | Best For |
| :--- | :--- | :--- |
| **Local group** | None | Transfer on the local network. The group's managing device approves new members. |
| **Device center account** | A device center | Synchronize the device list and approve or remove devices across networks. |
| **Web guest** | A reachable HTTPS web app | Use a supported temporary invitation for a one-to-one transfer in the browser. |

## Pair Locally in 3 Minutes

1. Open RuxHop on the desktop, name the computer, and create a local device group.
2. Open **Add device**. On the second device, enter the **9-digit connection code**, paste the full invitation, or scan the QR code in a client with a scanner.
3. **Verify that the confirmation digits match on both devices before approving.** A local group invitation is valid for five minutes and can be used once.
4. Drag files or folders onto the window (or click Send next to any device). Recipients confirm incoming files by default.

## Transfer Capabilities

- **Batching** — send up to 500 items together and cancel or retry individual transfers from the transfer view.
- **Folders**: Automatically packaged into a ZIP stream; recipients never auto-extract or overwrite existing filenames.
- **Resume & Integrity**: Resending an interrupted file resumes from partial length and verifies **SHA-256** on completion.
- **File Ceiling**: Native clients support up to **128 GiB** per file; browser clients support up to **96 MiB** per file (up to 100 queued files / 288 MiB total).

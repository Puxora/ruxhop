# iPhone Build & Share Extension

The iOS project builds both the main **RuxHop** app and the **RuxHopShare** system Share Extension, sharing a single Keychain access group without extra App Group containers.

## Generate the Xcode Project on macOS

Requires full Xcode, Command Line Tools, Homebrew, and stable Rust:

```sh
brew install xcodegen
bash ios/build.sh device
open ios/RuxHop.xcodeproj
```

For unsigned Apple Silicon simulator verification, run `bash ios/build.sh simulator`.

## Signing Checklist

1. Replace `ROOT_BUNDLE_ID` with your own reverse-DNS identifier (persist it in `ios/project.yml`).
2. Select the same Team under **Signing & Capabilities** for both targets; keep `.share` appended to the extension Bundle ID.
3. Verify both targets share `$(AppIdentifierPrefix)$(ROOT_BUNDLE_ID)` in **Keychain Sharing**.
4. Enable Developer Mode on your iPhone and run on device.

## Sending & Receiving

- Send up to 30 attachments at once from **Photos** or **Files** via the iOS Share sheet (keep the share sheet open until complete).
- Keep the main RuxHop app in the foreground when receiving files from computers or Linux servers.

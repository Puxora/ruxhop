# iPhone Build & Share Extension

The iOS project builds the **RuxHop** app and its **RuxHopShare** extension. Both use the same Keychain access group. Build and sign the app for your own device with Xcode. See the [full iPhone build guide](https://github.com/Puxora/ruxhop/blob/main/ios/README.en-US.md).

On a Mac, select iPhone on the [download page](/download), extract the Xcode project and open `ios/RuxHop.xcodeproj`. The archive includes the device library. Continue with the signing checklist below.

## Generate the Xcode Project from Source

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

- On your local network, enter a 9-digit connection code, paste the full invitation, or scan the QR code. Check the verification digits on both devices before approving.
- To use an account, sign in to the same HTTPS device center or scan a one-time authorization QR code from a signed-in device.
- Send up to 30 attachments at once from **Photos** or **Files** via the iOS Share sheet (keep the share sheet open until complete).
- Keep the main RuxHop app in the foreground when receiving files from computers or Linux servers.

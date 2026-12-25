# Build and sign RuxHop for iPhone

[简体中文](README.md) · [AGPL-3.0 license](../LICENSE)

The project builds the RuxHop app and its RuxHopShare extension. The app manages devices, scans invitations, and receives files. The extension sends items from Photos and Files to a selected device. Both targets use the same Keychain access group.

## Generate the Xcode project

Use full Xcode with its command-line tools, Homebrew, and stable Rust installed with rustup. Open Xcode once to complete setup and sign in with your Apple account. From the repository root, run:

```sh
brew install xcodegen
bash ios/build.sh device
open ios/RuxHop.xcodeproj
```

The script builds an arm64 Rust library and runs XcodeGen. RuxHop targets iOS 16 or later. Run the script again after changes to Rust code. Use `bash ios/build.sh simulator` for an unsigned Apple Silicon simulator build.

1. Set `ROOT_BUNDLE_ID` to your own reverse-domain identifier in Xcode, for example `com.example.myruxhop`. Put a persistent change in `project.yml` so XcodeGen includes it when it regenerates the project.
2. Select the same Personal Team and automatic signing for both targets under **Signing & Capabilities**. Use the app's bundle identifier with a `.share` suffix for the extension.
3. Check Keychain Sharing on both targets. Each target should use the same group corresponding to `$(AppIdentifierPrefix)$(ROOT_BUNDLE_ID)`. Check the team prefix and signing settings if Keychain access fails.
4. Connect and trust your iPhone, then enable Developer Mode when prompted. Select the RuxHop scheme and your device and click **Run**. Personal Team provisioning profiles expire after seven days. Build and install again when the profile expires. [Apple account guide](https://developer.apple.com/help/account/basics/about-your-developer-account/) · [Keychain sharing](https://developer.apple.com/documentation/security/sharing-access-to-keychain-items-among-a-collection-of-apps/)

## Sign in to a device center

Select **Sign in to Device Center** on the welcome screen, device list, or Settings. Enter the center's HTTPS address, including its port if needed. Sign in with an account or scan the authorization code from another signed-in device. Verify the center address before confirming. RuxHop stores the device identity in Keychain and shares the current authorized roster with the extension. Signing out restores the previous local device group.

Enable Internet Transfer for transfers across networks and with browsers. Connection Details shows the selected path and traffic. Use the clipboard view to send text or an image and copy the item at the receiver. In the received files view, save media to Photos or export files to another location.

## Send photos in a local device group

1. Connect the two devices to a Wi-Fi network where they can reach each other. Create a local device group on the desktop and open **Add device**.
2. Open RuxHop on the iPhone and allow local network access. Enter or paste the 9-digit connection code, or scan the invitation QR code. Check the verification digits on both devices before approving on the inviting device.
3. Confirm that the desktop appears on your iPhone. Select a photo in Photos, open the share sheet, and choose RuxHop. Use **More** if it is your first time using the extension.
4. Select the recipient and approve the incoming request on the desktop. Keep the share sheet open through completion. The extension accepts up to 30 attachments and can send two files at once to native devices. Browser transfers send the attachments individually.
5. For a transfer to the iPhone, keep the main app in the foreground and approve incoming files. You can then share them or access them in Files. To test across networks, enable Internet Transfer on both devices before switching the iPhone to cellular.

## Preview limits

- Photos can provide different file representations depending on sharing options. Large files and long videos may exceed the extension's memory or time limits.
- RuxHop cleans up its staged files when a transfer finishes or is canceled normally. The system manages sandbox storage when it terminates the extension.
- If the cached device list expires, open the app to synchronize it. Locking the screen or leaving the app in the background can interrupt a transfer.
- GitHub Actions verifies the Apple Silicon simulator build. Test device signing, permission prompts, and the Photos sharing workflow on an iPhone.

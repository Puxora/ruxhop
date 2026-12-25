# RuxHop for Android

[简体中文](README.md) · [AGPL-3.0 license](../LICENSE)

The native Android app uses Kotlin and Jetpack Compose. Its home, devices, clipboard, transfers, and settings screens follow the same workflows as the iPhone app.

- `app` contains the Compose screens, state for devices and transfers, and Android integration for file selection, sharing, clipboard, and notifications.
- `native` provides the JNI bridge to the shared Rust core for device identity, pairing, permissions, networking, and file transfer.
- The string resources contain the English and Simplified Chinese text. The Compose theme defines the visual styles.

## Download the signed APK

The ARM64 package supports Android 8.0 (API 26) and later. Starting with v0.5.7, GitHub Actions signs release APKs with the RuxHop signing key. Android blocks in-place upgrades from the v0.5.6 debug APK because its signing key differs. [RuxHop releases](https://github.com/Puxora/ruxhop/releases/latest)

## Build a debug APK

Build a debug APK using JDK 17, Android SDK 36, Build Tools 35.0.0, NDK 28.2.13676358, and Rust. In Windows PowerShell, run these commands from the `android` directory.

```powershell
# Replace this path with your Android SDK directory.
$env:ANDROID_HOME = 'C:\Android\Sdk'
$env:ANDROID_NDK_HOME = Join-Path $env:ANDROID_HOME 'ndk\28.2.13676358'
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked --version 4.1.2
.\gradlew.bat :app:assembleDebug
```

Gradle uses its debug signing key and writes the APK to `app/build/outputs/apk/debug/app-debug.apk`. To test on an x86-64 emulator, install the `x86_64-linux-android` Rust target and run `.\gradlew.bat -PruxhopAbis=x86_64 :app:assembleDebug`.

## Test on your device

1. Sign in to the official or your private device center and confirm that your devices can see one another. Also try joining a local device group with a 9-digit connection code.
2. Send files in both directions between Android and desktop. Share several files from Android Files or Photos and check target selection, progress, refusal, cancellation, and export.
3. Send clipboard text and an image, then copy the received clipboard items on the target device.
4. Allow notifications, start a transfer, and check that the transfer notification clears on completion.

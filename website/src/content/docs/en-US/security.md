# Trust Boundaries and Building From Source

## Trust and privacy

- Each device generates its own identity. Windows protects its key with DPAPI, and Apple clients use the system Keychain. Linux protects the state directory and private key with file permissions. See the [Linux CLI data guide](https://github.com/Puxora/ruxhop/blob/main/crates/cli/README.en-US.md#local-data).
- Device centers synchronize accounts, device lists, and permissions. Devices verify each other's identities and encrypt the payload end to end. Relays forward encrypted traffic and can observe device identifiers, IP addresses, connection times, and traffic volumes. The center and the server that delivers the web application are part of the trust boundary.
- Files saved on the receiving device, including partial downloads, are protected by its operating system permissions. Local history and the device list are stored on the device.
- Internet Transfer and desktop CLI control are off by default. In LAN mode, devices discover peers locally, and signed-in devices still synchronize their lists with the center. The desktop CLI uses the current system user's local identity and permissions after you enable it.
- Removal takes effect on other devices when they receive the updated list. An offline device can retain its previous list until synchronization or the end of its cached lease. The default device-center lease is 24 hours.

Preview releases have not undergone an independent security audit. Use non-sensitive files for initial tests.

## Build the desktop app

Use Node.js 22.12 or later, stable Rust, and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/). Windows requires the MSVC build tools, Windows SDK, and WebView2. Git checkouts and GitHub's automatically generated source archives both build the browser module from source. Prepare the WebAssembly toolchain below before the first build.

```sh
npm ci
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm run desktop
```

To build a standalone Windows executable, run `npm run package`. To build the NSIS installer, run `npm exec -- tauri build --bundles nsis`. On macOS, `npm exec -- tauri build --bundles app` builds `target/release/bundle/macos/RuxHop.app`. The release workflow builds on native platforms and embeds the matching desktop CLI. [GitHub Actions](https://github.com/Puxora/ruxhop/blob/main/.github/workflows/verify.yml)

For the front-end tests and tests across the Rust workspace, run:

```sh
npm run test:web
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

## Build the web app

Use Clang and LLVM tools that support the `wasm32-unknown-unknown` target. In the macOS workflow, Homebrew LLVM supplies the Clang and llvm-ar paths through `CC_wasm32_unknown_unknown` and `AR_wasm32_unknown_unknown`. The development and build scripts generate the module when it is missing. After editing `crates/web` or the transfer protocol, regenerate the module before building the site.

```sh
npm run wasm
npm run build
npm run preview
```

Serve `dist/` from an HTTPS origin you control with `application/wasm` configured for `.wasm` assets. Use `node scripts/center-web.mjs` to copy the build to `center/web` before building the device center. The icon source is `assets/ruxhop.png`. Run `npm run icons` after replacing it.

## Source layout

| Path | Purpose |
| --- | --- |
| `crates/wire`, `crates/core` | Shared protocol, pairing, device identity, and file transfer |
| `crates/client`, `crates/cli` | Desktop and CLI tasks, file queues, and the Linux service |
| `crates/web` | Browser transfers and the WebAssembly bridge |
| `src`, `src-tauri` | Desktop and web interface, and native desktop integration |
| `center`, `crates/relay`, `deploy/relay` | Device center and standalone relay deployment |
| `android`, `ios` | Native mobile apps and share integration |

## Check a deployment

See the [device center guide](https://github.com/Puxora/ruxhop/blob/main/center/README.en-US.md) for service and relay checks. For the live web transfer test, use a loopback test center and a dedicated test account. Provide `RUXHOP_QA_USER`, `RUXHOP_QA_PASSWORD`, and `RUXHOP_PORT` to `node --test tests/relay-live.test.mjs` after building the web app. The test exercises file receipt, cancellation, clipboard transfer, and connection reuse.

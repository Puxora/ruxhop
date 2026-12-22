# Data Boundaries & Building From Source

## Trust & Privacy Boundaries

- **Local Device Keys**: Generated per machine and stored in Windows DPAPI or Apple Keychain. Never copy identity files across machines.
- **QUIC Peer Verification**: Iroh verifies peer public keys and encrypts payloads end to end; pairing confirmation numbers derive from TLS exporters.
- **No Cloud File Storage**: Device centers sync authenticated rosters only. Relays forward ciphertext, though relay operators can observe metadata (peer IDs, IP addresses, session duration, and volume).
- **Explicit Controls**: Internet transfers, local CLI control, and per-device auto-receive are all off by default.

> Preview `0.5.5` has not undergone an independent third-party security audit. Evaluate with non-sensitive test files first.

## Build Desktop From Source

Requires **Node.js 22.12+**, stable **Rust**, and Tauri platform prerequisites:

```sh
npm ci
npm run desktop
```

Package and run full verification:

```sh
npm run package
npm run test:web
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

### Web & WebAssembly

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm run wasm
npm run build
```

Serve `dist/` over HTTPS with `application/wasm` configured for `.wasm` assets.

# RuxHop Linux CLI

[简体中文](README.md) · [AGPL-3.0 license](../../LICENSE)

The CLI sends and receives files from a local shell or an SSH session. The release archives contain a static `ruxhop` binary for x86_64 or ARM64, suitable for servers without a graphical environment.

## Install and start

The installer selects the archive for your CPU and verifies its checksum.

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

For a manual install, run `uname -m` and download the matching archive and `.sha256` file from [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest). This example uses the x86_64 archive.

```sh
sha256sum -c ruxhop-cli-0.5.5-linux-x86_64.tar.gz.sha256
tar -xzf ruxhop-cli-0.5.5-linux-x86_64.tar.gz
cd ruxhop-cli-0.5.5-linux-x86_64
./install.sh
export PATH="$HOME/.local/bin:$PATH"
ruxhop -v
ruxhop login
ruxhop start
ruxhop
```

By default, the installer puts the binary in `~/.local/bin`. You can pass a writable absolute path or run the extracted `./ruxhop` directly. Use the same Linux account to install, sign in, and run the CLI. To upgrade, let active transfers finish, install the new version, and run `ruxhop restart`. Your device identity and configuration are retained.

During interactive sign-in, enter the center's HTTPS URL, your username and password, and a device name. Use the keyboard to select the devices you trust to send files automatically. Press Enter to save or Esc to keep your current settings. If you already started the receiver in the sign-in wizard, skip the separate `ruxhop start`. Run `ruxhop c` to change the receive policy later.

Use HTTPS except for a local loopback center. Enable Internet Transfer at both ends for cross-network transfers. Signed-in devices still synchronize their device lists with the center.

- Use `ruxhop login --grant` and paste the full one-time authorization from a signed-in device. Check the center address before confirming.
- Use `ruxhop logout` to unregister this device and return to its previous local group.
- Use the [local group workflow](#local-device-group) to pair devices on your network.

## Shared relay pool

If your center enables Linux DO, GitHub, or Google sign-in, open `/?login` on a device with a browser. Sign in and paste the full authorization into `ruxhop login --grant`. Pass `--server` to check the authorization against a specific center. A one-time authorization is valid for two minutes.

Accounts use the official relay by default on a center with a shared pool. A community relay operator can see public device identifiers, IP addresses, and traffic metadata. Transfer contents are encrypted in transit. The relay setting applies across the account's devices.

```sh
ruxhop config set pool on
ruxhop status --json
ruxhop config set pool off
```

Read `center.pool.source` in status output to see the assigned relay. Relay throughput limits apply to relayed traffic.

## Send files and folders

```sh
ruxhop
ruxhop send Windows-PC ./report.pdf
ruxhop s a83f21e4 ./report.pdf ./dist
ruxhop send ./report.pdf --to "Office Mac"
ruxhop send ./report.pdf
ruxhop h
```

`ruxhop` shows the local device, online peers, and active transfers. Use `ruxhop status -a` for offline peers and detailed settings. Connection details appear once a connection has selected a route. A short-lived command may need time to discover peers if the receiver service is stopped.

Specify a device name, a unique device ID prefix of at least six characters, or a full device ID. Use the full ID for duplicate names or prefixes. Pass `--to` to distinguish a device name from an input path. Omitting the target opens the device picker.

Each batch accepts up to 500 items and the protocol permits up to 128 GiB per file or ZIP, subject to available resources. A folder is staged as a ZIP before sending. Symlinks and special files are skipped. The receiver keeps existing files and gives duplicates a new name. Send the same file again to resume a partial transfer and verify its SHA-256 checksum.

## History and cancellation

Run `ruxhop h` in another terminal with the same Linux user and `RUXHOP_HOME` as the receiver.

| Key | Action |
| --- | --- |
| Up / Down or K / J | Select a batch or file |
| Enter | Show file names, sizes, and status |
| X, then Y | Cancel the selected batch or the active file in its details |
| N or Esc | Dismiss confirmation or return to the batch list |
| Q or Ctrl+C | Close the view and leave background transfers running |

`ruxhop w` shows live transfers. `ruxhop x` opens the cancellation picker and `ruxhop x --file` targets only the active file. Completed files and eligible partial files are kept. Recent history retains up to 80 file records.

`ruxhop h --json` returns `history`, and `ruxhop w --json` returns active `jobs`. Run `ruxhop x JOB_ID --yes --json` to cancel a job without prompting, using a full or unique prefix of `jobs[].id`. Status JSON reports `incoming`, `done` bytes, and `size` bytes. Redirected output is a snapshot. Use `NO_COLOR=1` for plain interactive output.

## Receive settings

On the receiver, use `ruxhop` to verify the sender's device ID before allowing automatic receipt. The interactive `ruxhop c` menu can select multiple authorized devices.

```sh
ruxhop config allow a83f21e4
ruxhop config list
ruxhop config deny a83f21e4
ruxhop config set receive-dir /data/inbox
ruxhop config set min-free 2GiB
ruxhop config set max-size 10GiB
```

| `auto-receive` | Foreground receiver | Background receiver |
| --- | --- | --- |
| `selected` | Accepts allowed devices and prompts for other authorized peers | Accepts only allowed devices |
| `manual` or `false` | Prompts for each request | Refuses requests |
| `all` or `true` | Accepts trusted devices excluding guests | Accepts trusted devices excluding guests |
| `off` | Refuses requests | Refuses requests |

The default is `selected` with an empty allowlist. Local groups and center accounts have separate allowlists. The `allow` and `deny` commands manage the list for `selected`. With `all` enabled, set `ruxhop config set auto-receive selected` to authorize devices individually.

If an online recipient refuses a file, use `ruxhop h` on the receiver to check the policy, allowlist, size limit, and disk space. Scripts can check `items[].status` and the optional `error` field for details such as `notAllowed`, `receiveOff`, `manualOnly`, `declined`, `noResponse`, `tooLarge`, or `noSpace`.

## Run a receiver

| Command | Use |
| --- | --- |
| `ruxhop start` | Start a background receiver or reuse the existing one |
| `ruxhop stop`, `ruxhop restart` | Stop or restart after active transfers finish |
| `ruxhop receive` or `ruxhop r --dir ./inbox` | Receive in the foreground with an optional temporary output directory |
| `ruxhop config` or `ruxhop c` | Configure the CLI interactively or print settings in a non-interactive shell |
| `ruxhop history` or `ruxhop h` | Show transfers and recent history |
| `ruxhop watch` or `ruxhop w` | Show live transfers |
| `ruxhop cancel` or `ruxhop x` | Confirm cancellation of the selected batch or use `--file` for one active file |
| `ruxhop update` | Check for a GitHub release and show the download |
| `ruxhop -h`, `ruxhop send -h` | Show command help |

Run at most one receiver per state directory. The recipient must stay online during a transfer. With user-level systemd, `start` creates `ruxhop.service`, and `ruxhop config set autostart true` enables it on login. Set it to `false` to disable autostart. Ask your administrator about lingering for boot-time startup or continued operation after the last SSH session closes. Check with `loginctl show-user "$USER" -p Linger`.

For a background receiver that needs a proxy to reach the center, set its `HTTPS_PROXY`, `HTTP_PROXY`, or `NO_PROXY` in the user service configuration and restart. A foreground receiver uses the launching process's environment. With an independent `RUXHOP_HOME` or no user systemd, the CLI uses a detached process. Its lifetime depends on the session manager.

## Local device group

1. On the managing device, run `ruxhop group create --name Home` if it has no group.
2. Run `ruxhop group invite` and keep the terminal open. It displays a 9-digit connection code, the full invitation, and a QR code if the terminal is wide enough.
3. On the joining device, scan the invitation or run `ruxhop group join --name Server` and paste the code or full invitation. With a self-hosted center you can specify its address with `--server` when entering a code manually.
4. Compare the verification digits on both devices and confirm only when they match. Remove a local group member with `ruxhop group revoke DEVICE_ID`.
5. Run `ruxhop start` on devices that should receive in the background and set their receive policy.

## Agent Skill and background tasks

```sh
ruxhop skill
ruxhop skill status
ruxhop skill codex
ruxhop skill claude
ruxhop skill status --json
```

The global skill installs to `~/.agents/skills/ruxhop/SKILL.md`. Per-agent installs use `~/.codex/skills/` or `~/.claude/skills/`. Run the CLI and agent under the same system user and state directory. Start a new agent session after installation.

To send after an SSH session ends, start the receiver service and submit a detached task. Replace the example device ID and task ID with your device ID and the returned `taskId`.

```sh
ruxhop send ./report.pdf ./photos --to a83f21e4 --detach --json
ruxhop task task-b12345678 --json
ruxhop cancel task-b12345678 --yes --json
```

Keep the input files and the receiver process available until the task finishes. The queue handles one detached batch at a time. Use `status` on the task response to distinguish `queued`, `running`, `completed`, `partial`, `failed`, and `cancelled`. Inspect `items` for each file. Active detached tasks appear in `status --json` and `watch --json`. History JSON includes recent task summaries for the current process and a separate persistent history of file records.

## Automation

```sh
ruxhop status --json
ruxhop send ./release.zip --to a83f21e4 --json
ruxhop history --json
ruxhop watch --json
ruxhop config set internet on
ruxhop config set language en-US
ruxhop config set language zh-CN
```

Provide credentials as a single line on standard input from a credential manager.

```sh
ruxhop login --server https://files.example.com --user admin --name Build --password-stdin --internet on --json < /run/secrets/ruxhop-password
ruxhop login --grant-stdin --name Build --json < /run/secrets/ruxhop-grant
```

Most commands print one object containing `success` in JSON mode. `receive --json` prints listening and receiving events line by line. Specify a target for scripted sends. Interactive pairing requires human verification.

| Exit code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Configuration, system, or other error |
| 2 | Invalid arguments, ambiguous target, or a terminal is required |
| 3 | Sign-in or permission error |
| 4 | Discovery, connection, or session failure |
| 5 | Refusal or partial batch failure |
| 6 | Busy |
| 130 | Canceled |

## Local data

The default state directory is `$XDG_STATE_HOME/ruxhop` or `~/.local/state/ruxhop` if the variable is unset. Set `RUXHOP_HOME` to an absolute path for a separate state directory. RuxHop expects mode 0700 on the state directory and mode 0600 on `identity.key`. Keep the identity on the original machine and restore the original key if it is lost or damaged. Incoming files go to `~/RuxHop` by default. Clipboard synchronization is available in the graphical clients.

## Build from source

From the repository root on Linux, use stable Rust and a C toolchain.

```sh
cargo build --locked --release -p ruxhop-cli
./target/release/ruxhop-cli -v
cargo test --locked -p ruxhop-cli -p ruxhop-client -p ruxhop-core -p ruxhop-wire
```

Static packages on x86_64 Ubuntu require `musl-tools`. Cross-building for ARM64 also requires `gcc-aarch64-linux-gnu` and `libc6-dev-arm64-cross`. The packaging script needs Python 3 and GNU tar. Artifacts are written to `target/packages`.

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
bash scripts/package-cli.sh x86_64
bash scripts/package-cli.sh aarch64
```

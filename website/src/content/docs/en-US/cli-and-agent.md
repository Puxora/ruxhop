# Linux CLI & AI Agent Skill

RuxHop provides a standalone static **Linux CLI** and a built-in **same-user local CLI + Agent Skill** for Windows and macOS desktop apps.

## Install Linux CLI

The quick installer downloads the archive for your CPU from GitHub, verifies its checksum, and installs the CLI into `~/.local/bin`.

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

To install manually, check your architecture with `uname -m` and download the matching archive and `.sha256` file from [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest).

```sh
sha256sum -c ruxhop-cli-0.5.5-linux-x86_64.tar.gz.sha256
tar -xzf ruxhop-cli-0.5.5-linux-x86_64.tar.gz
cd ruxhop-cli-0.5.5-linux-x86_64
./install.sh
export PATH="$HOME/.local/bin:$PATH"
ruxhop -v
```

To use a device center, run `ruxhop login` and then `ruxhop start` to start the background receiver.

## Pair with a local device group

On the managing Linux device, run `ruxhop group create --name Home` if you need a new group. Run `ruxhop group invite` and keep the terminal open. It displays a 9-digit connection code, the full invitation, and a QR code when the terminal is wide enough.

Run `ruxhop group join` on the joining Linux device, or scan the invitation in a client with a QR scanner. Compare the confirmation digits on both devices before approving.

## Everyday Commands

```sh
ruxhop status -a
ruxhop send Windows-PC ./report.pdf
ruxhop send ./dist --to "Office Mac"
ruxhop h
ruxhop c
```

## Desktop Bundled CLI & JSON Output

Start the Windows or macOS desktop app once to register the bundled CLI. On Windows the command is in `%LOCALAPPDATA%\RuxHop\bin`, and on macOS it is in `~/.local/bin`. Open a new shell after installation. If the CLI settings show an installation conflict, check the path and retry after resolving the conflict.

Enable **Allow Local CLI Control** under **Settings → AI & CLI** to send or manage transfers from the shell. It is off by default. It gives processes running as the same system user access to the desktop app's local transfer controls. The app uses a named pipe on Windows or a Unix socket on macOS. Replace the example device name and task ID with the values returned by your own app.

```sh
ruxhop status --json
ruxhop send "report.zip" --to "Office PC" --detach --json
ruxhop task task-b12345678 --json
ruxhop cancel task-b12345678 --yes --json
ruxhop watch --json
```

## Install AI Agent Skill

- **Desktop**: Open **Settings → AI & CLI → Install Agent Skill** and choose **Global** (`~/.agents/skills/ruxhop/SKILL.md`), Codex, or Claude Code.
- **Linux**: Run `ruxhop skill` (or `ruxhop skill codex` / `ruxhop skill claude`), and check installation paths with `ruxhop skill status`.

See the [full Linux CLI guide](https://github.com/Puxora/ruxhop/blob/main/crates/cli/README.en-US.md) for receive policies, JSON output, and background tasks.

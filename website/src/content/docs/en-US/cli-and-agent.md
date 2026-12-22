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
ruxhop login && ruxhop start
```

## Everyday Commands

```sh
ruxhop status -a
ruxhop send Windows-PC ./report.pdf
ruxhop send ./dist --to "Office Mac"
ruxhop h
ruxhop c
```

## Desktop Bundled CLI & JSON Output

Enable **Allow Local CLI Control** under **Settings → AI & CLI** on Windows or macOS. Desktop communicates over a same-user Named Pipe (Windows) or Unix Socket (macOS) with **no extra open network port or MCP server required**:

```sh
ruxhop status --json
ruxhop send "report.zip" --to pulab --detach --json
ruxhop task <taskId> --json
ruxhop cancel <taskId> --yes --json
ruxhop watch --json
```

## Install AI Agent Skill

- **Desktop**: Open **Settings → AI & CLI → Install Agent Skill** and choose **Global** (`~/.agents/skills/ruxhop/SKILL.md`), Codex, or Claude Code.
- **Linux**: Run `ruxhop skill` (or `ruxhop skill codex` / `ruxhop skill claude`), and check installation paths with `ruxhop skill status`.

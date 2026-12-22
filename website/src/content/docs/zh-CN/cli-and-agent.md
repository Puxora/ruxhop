# Linux CLI 与 AI Agent Skill

RuxHop 同时提供独立运行的 **Linux 静态命令行客户端**，以及桌面端内置的 **本机 CLI 与 Agent Skill 集成**，让你在终端脚本和 AI 对话中都能直接跨设备发文件。

## Linux CLI 安装与启动

快速安装命令会从 GitHub 下载与你的架构匹配的压缩包，校验后安装到 `~/.local/bin`。

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

手动安装时，运行 `uname -m` 确认架构，在 [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest) 下载对应的压缩包与 `.sha256` 文件。

```sh
sha256sum -c ruxhop-cli-0.5.5-linux-x86_64.tar.gz.sha256
tar -xzf ruxhop-cli-0.5.5-linux-x86_64.tar.gz
cd ruxhop-cli-0.5.5-linux-x86_64
./install.sh
export PATH="$HOME/.local/bin:$PATH"
ruxhop -v
```

使用设备中心时，运行以下命令登录并启动后台收件：

```sh
ruxhop login
ruxhop start
ruxhop
```

## 加入本地设备组

如果需要新建设备组，在管理设备运行 `ruxhop group create --name Home`。接着运行 `ruxhop group invite` 并保持终端打开。终端会显示 **9 位连接码**、完整邀请和二维码。二维码需要足够的终端宽度。

要加入的 Linux 设备运行 `ruxhop group join`，也可以在支持扫码的客户端扫描邀请。两台设备显示的核对数字一致时，再批准加入。

## 常用发送与管理命令

```sh
# 查看本机与在线设备（加 -a 查看离线设备与完整设置）
ruxhop status -a

# 发送单个或多个文件、文件夹给指定设备
ruxhop send Windows-PC ./report.pdf
ruxhop send ./dist --to "Office Mac"

# 交互式历史记录、实时进度与取消任务（回车看明细，Q 退出）
ruxhop h

# 修改允许自动收件的设备名单
ruxhop c
ruxhop config allow a83f21e4
```

## Windows / macOS 桌面内置 CLI

安装桌面版并启动一次后，RuxHop 会自动配置用户级 `ruxhop` 命令。Windows 位于 `%LOCALAPPDATA%\RuxHop\bin\ruxhop.exe`，macOS 位于 `~/.local/bin/ruxhop`。安装后打开新的终端。若设置页显示路径冲突，处理后点重试。

在 **设置 → AI 与命令行** 开启 **允许本机命令行控制**，就可以从终端收发和管理任务。执行时请将下面的设备名、设备 ID 和任务 ID 换成自己的值。

```sh
ruxhop status --json
ruxhop send "report.zip" --to "Office PC" --detach --json
ruxhop task task-b12345678 --json
ruxhop cancel task-b12345678 --yes --json
ruxhop watch --json
ruxhop history --json
```

命令行控制默认关闭。开启后，同一系统用户下运行的程序可以访问桌面端的本地传输控制。Windows 使用命名管道，macOS 使用 Unix 套接字。

## 安装 AI Agent Skill

- **桌面端**：在 **设置 → AI 与命令行 → 安装 Agent Skill** 中选择 **全局**（安装至 `~/.agents/skills/ruxhop/SKILL.md`，Codex 与兼容 Agent 共用），或单独安装给 Codex / Claude Code。
- **Linux CLI**：直接执行 `ruxhop skill` 全局安装，`ruxhop skill status` 查看状态，也可使用 `ruxhop skill codex` 或 `ruxhop skill claude`。

详见 [Linux CLI 完整指南](https://github.com/Puxora/ruxhop/blob/main/crates/cli/README.md)，包括收件策略、JSON 输出和后台任务。

# Linux CLI 与 AI Agent Skill

RuxHop 同时提供独立运行的 **Linux 静态命令行客户端**，以及桌面端内置的 **本机 CLI 与 Agent Skill 集成**，让你在终端脚本和 AI 对话中都能直接跨设备发文件。

## Linux CLI 安装与启动

快速安装命令会从 GitHub 下载与你的架构匹配的压缩包，校验后安装到 `~/.local/bin`。

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

手动安装时，运行 `uname -m` 确认架构，在 [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest) 下载对应的压缩包与 `.sha256` 文件。

```sh
sha256sum -c ruxhop-cli-0.5.4-linux-x86_64.tar.gz.sha256
tar -xzf ruxhop-cli-0.5.4-linux-x86_64.tar.gz
cd ruxhop-cli-0.5.4-linux-x86_64
./install.sh
export PATH="$HOME/.local/bin:$PATH"
ruxhop -v
```

初始化登录并启动后台收件服务（支持 systemd 用户级自启动）：

```sh
ruxhop login
ruxhop start
ruxhop
```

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
ruxhop config allow <发送方ID>
```

## Windows / macOS 桌面内置 CLI

安装桌面版并启动一次后，RuxHop 会自动配置用户级 `ruxhop` 命令（Windows 位于 `%LOCALAPPDATA%\RuxHop\bin\ruxhop.exe`，macOS 位于 `~/.local/bin/ruxhop`）。

前往桌面端 **设置 → AI 与命令行** 开启 **允许本机命令行控制** 后，即可执行：

```sh
ruxhop status --json
ruxhop send "report.zip" --to pulab --detach --json
ruxhop task <任务ID> --json
ruxhop cancel <任务ID> --yes --json
ruxhop watch --json
ruxhop history --json
```

> 桌面命令通过仅限同一系统用户的本机通道（Windows 命名管道 / macOS Unix 套接字）复用桌面端身份与发送队列，**无需 MCP 或开放额外的网络监听端口**。命令行控制默认关闭。

## 安装 AI Agent Skill

- **桌面端**：在 **设置 → AI 与命令行 → 安装 Agent Skill** 中选择 **全局**（安装至 `~/.agents/skills/ruxhop/SKILL.md`，Codex 与兼容 Agent 共用），或单独安装给 Codex / Claude Code。
- **Linux CLI**：直接执行 `ruxhop skill` 全局安装，`ruxhop skill status` 查看状态，也可使用 `ruxhop skill codex` 或 `ruxhop skill claude`。

安装后在新会话中直接描述需求即可，例如：“用 RuxHop 把下载目录里的 report.zip 发给 pulab，确认是否收到了。”

# RuxHop Linux CLI

[English](https://github.com/Puxora/ruxhop/blob/main/crates/cli/README.en-US.md) · [AGPL-3.0 许可证](https://github.com/Puxora/ruxhop/blob/main/LICENSE.zh-CN.md)

在 SSH 终端或本地 Shell 中收发文件。支持 x86_64 与 ARM64，发布包里的 `ruxhop` 为静态可执行文件，可在没有图形界面的 Linux 上运行。

## 第一次使用

快速安装命令会识别当前架构并校验从 GitHub 下载的压缩包。

```sh
curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh && sh ruxhop-install.sh
```

手动安装时，运行 `uname -m` 查看架构，在 [GitHub Releases](https://github.com/Puxora/ruxhop/releases/latest) 下载对应的压缩包和 `.sha256` 文件。以下以 x86_64 为例，在下载目录执行。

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

安装脚本默认把程序放在 `~/.local/bin`。也可传入有写权限的绝对安装目录，或直接使用解压后的 `./ruxhop`。请用同一 Linux 用户安装、登录和运行。升级时，等待在途传输完成，安装新包后运行 `ruxhop restart` 加载新版。设备身份和配置会保留。

交互登录时输入设备中心 HTTPS 地址、用户名、密码和设备名称。登录后选择收件策略。推荐勾选允许自动收件的电脑或手机，用方向键移动，空格勾选，回车保存。可按提示启动后台接收。有用户级 systemd 时还可选择登录自启动。若已通过向导启动，跳过上面的 `ruxhop start`。按 Esc 跳过策略选择会保留当前设置，稍后可用 `ruxhop c` 修改。

只有本机回环地址可以使用 HTTP。首次默认只在局域网传文件，跨网传输请在收发两端开启互联网互传。已登录的客户端仍会访问设备中心刷新名单。

- 用 `ruxhop login --grant` 粘贴其他设备生成的完整一次性授权内容，核对中心地址后确认。服务器会成为账号中的常用设备。
- 用 `ruxhop logout` 从中心注销当前设备。若之前有本地设备组，退出后恢复该组。
- 不使用设备中心时，按下文的本地设备组流程配对。

## 公共账号与共享中继

中心启用 Linux DO、GitHub 或 Google 后，可在有浏览器的设备上打开中心的 `/?login`。登录后在 Linux 上执行 `ruxhop login --grant`，粘贴完整授权内容。也可以通过 `--server` 指定中心地址并校验授权来源。授权码两分钟内有效，不能重复使用。

使用支持共享池的中心时，账号默认使用官方中继。社区节点能看到设备公钥、IP 和流量信息，传输内容经过端到端加密。以下设置会影响这个账号的所有设备。仅在同意使用第三方节点时执行开启命令。

```sh
ruxhop config set pool on
ruxhop status --json
ruxhop config set pool off
```

状态里的 `center.pool.source` 表示当前分配的中继。直连文件不受账号中继带宽上限影响。仅处于局域网模式时，仍需开启互联网互传才能跨网。

## 发文件

```sh
ruxhop
ruxhop send Windows-PC ./report.pdf
ruxhop s a83f21e4 ./report.pdf ./dist
ruxhop send ./report.pdf --to "Office Mac"
ruxhop send ./report.pdf
ruxhop h
```

直接运行 `ruxhop` 等同于 `ruxhop status`。默认显示本机、在线设备和进行中的传输。`ruxhop status -a` 展开离线设备、完整设置和进度详情。本机始终排在第一行，在线、离线计数和发送目标均排除本机。宽终端下，指定设备模式还会显示本机允许哪些设备自动发来文件。连接建立后才会显示实际线路和延迟。未启动常驻服务时，单次命令刚启动可能还未发现全部设备。

目标支持设备名、至少 6 位的唯一 ID 前缀或完整 ID。同名或短 ID 重复时用完整 ID。目标与当前目录下的路径同名时用 `--to`。省略目标则进入选择菜单，方向键切换，回车发送，Esc 取消。

每批最多 500 项，单个文件或 ZIP 上限 128 GiB，实际可用容量还取决于接收方。源路径须存在且可访问。文件夹临时打包成 ZIP，请预留临时目录空间。符号链接和特殊文件不会随目录发送。接收端不会自动解压、执行或覆盖同名文件。传输过程中可按 Ctrl+C 取消，重新发送相同的文件时会尝试续传并校验 SHA-256。

## 查看传输和取消任务

另开一个 SSH 终端，使用运行收件服务的 Linux 用户和相同的 `RUXHOP_HOME`，执行 `ruxhop h`。不用再启动接收进程。交互终端自动刷新，正在传输的每批文件只占一行。传完后，同一行移到最近记录。

| 操作 | 效果 |
| --- | --- |
| ↑ / ↓ 或 K / J | 选择批次或文件 |
| Enter | 展开选中批次，查看文件名、大小和状态 |
| X → Y | 列表中取消整批，明细中只取消选中且正在传输的文件，后续文件继续传输 |
| N 或 Esc | 放弃取消操作。明细中按 Esc 返回列表 |
| Q 或 Ctrl+C | 退出查看，后台传输继续 |

只想等下一批文件时运行 `ruxhop w`，已结束的传输在此视图短暂停留。直接运行 `ruxhop x` 也可以选择传输并确认取消，`ruxhop x --file` 只取消当前文件。取消会保留已接收完成的文件和可供续传的部分数据。

新版原生发送端支持显示等待中的文件名。旧版发送端只提供序号，整批取消后可能继续发起同批请求，接收端会拦截后续文件。升级 CLI 后，等在途任务完成再运行 `ruxhop restart`，让后台服务加载新版本。

本机保留最近 80 条**文件**记录。超出保留范围的条目会标记为记录不全。旧版历史中没有批次信息的文件单独显示。

重定向或使用 `--json` 时只返回一次快照。`ruxhop h --json` 保持原来的 `history` 数组，`ruxhop w --json` 返回进行中的 `jobs`。自动化取消使用 `ruxhop x <任务ID> --yes --json`，任务 ID 从 `jobs[].id` 读取，也支持唯一前缀。未指定 ID 时不能跳过确认。

终端会根据宽度调整设备列。设置 `NO_COLOR=1` 可以关闭颜色。重定向为纯文本。脚本可读取 `ruxhop status --json` 的 `jobs`，其中 `incoming` 为 true 表示接收，`done` 是已完成字节数，`size` 是总字节数。

## 选定可以自动收件的设备

```sh
ruxhop config allow a83f21e4
ruxhop config list
ruxhop config deny a83f21e4
ruxhop config set receive-dir /data/inbox
ruxhop config set min-free 2GiB
ruxhop config set max-size 10GiB
```

在**接收端**先通过 `ruxhop` 核对发送方 ID。运行 `ruxhop c` 可以连续修改设置，在“授权设备”中一次勾选多台设备。白名单为空时，后台会拒收所有文件，状态页会显示提醒。自动接收名单按完整设备 ID 保存，本地组与设备中心分开管理。默认模式为 `selected`，初始名单为空。

| auto-receive 取值 | 前台终端 | 后台或无交互终端 |
| --- | --- | --- |
| `selected` | 名单内自动接收，其他授权设备需确认 | 仅接收名单内设备 |
| `manual` 或 `false` | 逐个确认 | 拒绝 |
| `all` 或 `true` | 自动接收全部可信的非访客设备 | 自动接收全部可信的非访客设备 |
| `off` | 拒绝 | 拒绝 |

`config allow` 和 `config deny` 维护的是 `selected` 模式名单。若启用了 `all`，应先用 `ruxhop config set auto-receive selected` 切回名单模式。配置的容量可按字节或 KiB、MiB、GiB 输入。磁盘预留量用于接收前检查，其他应用也可能在传输过程中占用空间。

### 设备在线却被拒收

先在接收端运行 `ruxhop h`，查看已配对设备最近的请求。传输被拒收时不写入收件文件，也不会计入已传输字节。检查接收端的策略、自动接收名单、单文件上限和可用空间。后台进程无法代替用户在前台确认。授权操作立即生效，需重新发送被拒绝的文件。

新版发送端会区分拒收和取消。与仅返回通用拒收信息的旧版本互传时，发送端无法判断具体原因。脚本可先检查 `items[].status`，再读取可选的 `error`。常见拒收原因有 `notAllowed`、`receiveOff`、`manualOnly`、`declined`、`noResponse`、`tooLarge` 和 `noSpace`。

## 运行方式

| 命令 | 作用 |
| --- | --- |
| `ruxhop start` | 启动后台接收，重复执行复用原实例 |
| `ruxhop stop`、`ruxhop restart` | 停止或重启，正在传输时先完成或取消任务 |
| `ruxhop receive` 或 `ruxhop r --dir ./inbox` | 前台监听，临时目录仅本次生效，Ctrl+C 结束 |
| `ruxhop config` 或 `ruxhop c` | 交互配置。无交互终端时显示当前值 |
| `ruxhop history` 或 `ruxhop h` | 查看实时传输和最近记录 |
| `ruxhop watch` 或 `ruxhop w` | 只看实时传输 |
| `ruxhop cancel` 或 `ruxhop x` | 确认后取消选中批次，`--file` 只取消当前文件 |
| `ruxhop update` | 检查 GitHub 发布版本，手动下载安装 |
| `ruxhop -h`、`ruxhop send -h` | 查看帮助 |

同一个状态目录只运行一个收件实例。前台和后台模式相互切换前先退出原实例。两种模式下均可从另一个终端查看状态和发送文件。收件端需要保持在线，中心不暂存文件。

默认优先使用 `systemd --user`。第一次执行 `start` 时写入本用户的 `ruxhop.service`。用 `ruxhop config set autostart true` 开启用户服务自启动，改为 `false` 可关闭。若服务器需要在首次登录之前就启动服务，或在最后一次 SSH 注销后保持用户管理器运行，请让管理员核实该用户的 lingering 策略。可通过 `loginctl show-user "$USER" -p Linger` 查看。

设备中心请求由运行中的接收服务发出。通过代理访问中心时，请在 `ruxhop.service` 的用户服务配置中设置所需的 `HTTPS_PROXY`、`HTTP_PROXY` 或 `NO_PROXY`，然后重启服务。前台运行时使用启动进程的代理环境。

无用户级 systemd 或设置了独立的 `RUXHOP_HOME` 时使用独立后台进程。此模式不配置自启动和崩溃重启，实际存活时间受服务器会话策略限制。服务不会开放额外的 HTTP 控制端口。

## 本地设备组

1. 管理设备运行 `ruxhop group create --name Home`。已有设备组可跳过此步。
2. 在发起设备运行 `ruxhop group invite`，保持终端打开。终端会显示 9 位连接码、二维码和可复制的完整邀请。二维码需要足够的终端宽度。
3. 在新设备的连接页扫码，或运行 `ruxhop group join --name Server` 后粘贴 9 位连接码或完整邀请。手动输入连接码时，可以用 `--server` 指定自建设备中心。
4. 对照双方显示的核对数字，完全一致时才批准。配对码只用于发现设备。用 `ruxhop group revoke 设备ID` 移除成员。
5. 需要长期在线收件的设备运行 `ruxhop start`，再按需设置自动接收名单。

## 安装 Agent Skill

```sh
ruxhop skill                 # 全局安装，Codex 可直接使用
ruxhop skill status          # 查看每个入口的状态和实际路径
ruxhop skill codex           # 仅给 Codex 安装
ruxhop skill claude          # 仅给 Claude Code 安装
ruxhop skill status --json   # 供脚本读取
```

命令内置 Skill，不要求登录、联网或启动后台。请使用运行 Agent 的系统用户执行，安装后打开新的 Agent 会话。全局安装写入 `~/.agents/skills/ruxhop/SKILL.md`。单独安装时使用 `~/.codex/skills/ruxhop/` 或 `~/.claude/skills/ruxhop/`。如果全局已可用，Codex 不会重复安装。再次执行原命令可更新受管理的旧版，手动改动的文件会保留。

## 后台发送与 Agent

运行 `ruxhop start` 后，可把同一设备的多个文件一次提交给后台。下列命令中请用实际设备 ID 和回执中的完整任务 ID 替换示例值。

```sh
ruxhop send ./report.pdf ./photos --to a83f21e4 --detach --json
ruxhop task task-b12345678 --json
ruxhop cancel task-b12345678 --yes --json
```

- `--detach` 返回 `taskId` 和 `queued` 后可以退出 SSH。直到发送结束，请保留文件和后台进程。发送队列同一时间只处理一批，忙时返回 `busy`。升级旧服务后执行 `ruxhop restart`。
- `ruxhop task` 查询成功只说明找到了任务。根据 `status` 区分 `queued`、`running`、`completed`、`partial`、`failed`、`cancelled`，用 `items` 核对每个文件。对普通收件任务，可在 `watch --json` 的 `jobs` 中读取字节进度和文件 ID。
- `status --json` 和 `watch --json` 的 `tasks` 是正在发送的后台任务。`history --json` 的 `tasks` 是当前进程最近 80 批后台任务摘要，重启后清空。独立的 `history` 数组保留最近 80 条文件记录。
- 发布包内有 `skills/ruxhop/SKILL.md`。将 `ruxhop` 文件夹复制到 Agent 的技能目录即可使用，例如 Codex 等工具共用的 `~/.agents/skills/` 或 Claude Code 的 `~/.claude/skills/`。Agent 和收件后台须使用同一系统用户和相同的数据目录。

## 自动化

```sh
ruxhop status --json
ruxhop send ./release.zip --to a83f21e4 --json
ruxhop history --json
ruxhop watch --json
ruxhop config set internet on
ruxhop config set language en-US
ruxhop config set language zh-CN
```

脚本登录可通过标准输入提供单行密码或完整授权内容。下面的文件路径仅用于示例，请由凭据管理工具提供输入，避免把密码写进命令行、脚本或日志。

```sh
ruxhop login --server https://files.example.com --user admin --name Build --password-stdin --internet on --json < /run/secrets/ruxhop-password
ruxhop login --grant-stdin --name Build --json < /run/secrets/ruxhop-grant
```

普通命令在 `--json` 模式下向标准输出写一个 JSON 对象，包含 `success`。发送结果的 `items` 逐项列出状态。前台 `receive --json` 按行输出监听及接收事件。脚本发送应明确给出目标，交互式配对仍需人工核对。

| 退出码 | 含义 |
| --- | --- |
| 0 | 成功 |
| 1 | 配置文件、系统或其他错误 |
| 2 | 参数、目标歧义或缺少交互终端 |
| 3 | 登录或权限错误 |
| 4 | 未发现设备、连接或会话失败 |
| 5 | 拒收或部分文件发送失败 |
| 6 | 设备忙 |
| 130 | 取消 |

## 数据和权限

默认数据目录为 `$XDG_STATE_HOME/ruxhop`，未设置时为 `~/.local/state/ruxhop`。用绝对路径 `RUXHOP_HOME` 可创建独立配置。目录权限要求 0700，身份私钥 `identity.key` 使用 0600，仅由 Linux 文件权限保护。请勿复制设备身份给其他机器。密钥损坏或丢失时请恢复原密钥，程序不会为已有设备记录生成替代密钥。

接收文件默认保存在 `~/RuxHop`。CLI 不同步剪贴板。互联网互传关闭时，中心名单刷新与文件通道分开处理。重新上线后设备中心会同步授权变化。

## 从源码构建

在 Linux 仓库根目录使用稳定版 Rust 和 C 编译工具链。

```sh
cargo build --locked --release -p ruxhop-cli
./target/release/ruxhop-cli -v
cargo test --locked -p ruxhop-cli -p ruxhop-client -p ruxhop-core -p ruxhop-wire
```

在 x86_64 Ubuntu 构建静态包时需要 `musl-tools`，交叉编译 ARM64 还要安装 `gcc-aarch64-linux-gnu` 与 `libc6-dev-arm64-cross`。打包脚本另需 Python 3 和 GNU tar。成品位于 `target/packages`。

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
bash scripts/package-cli.sh x86_64
bash scripts/package-cli.sh aarch64
```

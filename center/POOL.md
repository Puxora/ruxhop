# 公共设备中心与共享中继

[English](POOL.en-US.md) · [预览使用条款](../LICENSE.zh-CN.md)

公共中心管理账号和设备名单，官方中继和社区节点负责转发。贡献者可以只运行一个共享节点，也可以在私有中心旁边用独立域名、进程、存储和凭证运行共享节点。原有的私有中心不需要注册到公共中心。

```text
                 公共设备中心
        账号 / 设备公钥 / 节点分配 / 限额
               PostgreSQL + Redis
             ↓                  ↓
      个人账号 E 的设备      个人账号 F 的设备
           ↕ 加密传输              ↕ 加密传输
         社区节点 A             官方节点
```

同一账号的设备优先直连。需要中继时，每个账号只分配一个地址。社区节点提供者能看到连接 IP、设备公钥、节点内的账号代号、流量和时间信息，无法通过节点接口列出设备名、账号名或读取文件内容。节点可以丢包、限流或离线，运营者也可修改节点程序。因此只邀请可信运营者，审核域名归属和 TLS 入口后再签发邀请。对敏感流量可只用官方节点或自己的私有中心。

## 运营公共中心

1. 准备两个 HTTPS 源地址，例如 `https://center.example.com/` 和 `https://relay.example.com/`。中心反代至本机 8096，官方中继反代至本机 3340。中继需要转发 `/relay` 的 WebSocket 升级，以及 `/ping` 和 `/generate_204`。中继与中心都无需把容器端口直接暴露到公网。
2. 从项目根目录执行 `npm ci`、`npm run wasm`、`npm run build` 和 `node scripts/center-web.mjs`，将同版本网页复制到 `center/web`。构建要求见[本地构建指南](../website/src/content/docs/zh-CN/security.md)。已附带网页的中心包可以跳过这一步。
3. 使用独立的部署目录和 Compose 项目。按 `center/.env.example` 在 `center/.env` 设置下列变量。占位值需要替换。为数据库、管理入口和每台中继分别运行一次 `openssl rand -hex 32`，各用一个不同的随机值。将密钥文件权限限制在部署用户。

```dotenv
RUXHOP_PUBLIC_URL=https://center.example.com/
RUXHOP_RELAY_URL=https://relay.example.com/
POSTGRES_PASSWORD=<随机十六进制密码>
RUXHOP_POOL_ADMIN_TOKEN=<独立的管理密钥>
RUXHOP_ACCOUNT_MBPS=4
WEB_CONCURRENCY=2
```

4. 在 `center` 目录运行下列命令。公共部署使用新 PostgreSQL 数据库，不会迁移现有 SQLite 账号。需要手工创建账号时执行第三行。启用第三方登录后也可以由用户自行登录。

```sh
docker compose -p ruxhop-public -f compose.public.yaml up -d --build
docker compose -p ruxhop-public -f compose.public.yaml ps
docker compose -p ruxhop-public -f compose.public.yaml exec center .venv/bin/python manage.py init example
```

5. 访问 `https://center.example.com/?pool`，输入管理密钥。先邀请与 `RUXHOP_RELAY_URL` 完全一致的官方节点，再按需邀请社区节点。邀请仅限指定源地址，在 15 分钟内激活。页面只显示一次邀请码。仅将邀请码与中心地址交给该节点运营者。管理密钥不会保存在网页本地存储。建议反向代理额外限制管理入口和管理 API 的来源，禁止日志记录请求体、授权头、Cookie 和 OAuth 回调查询串。
6. 在账号页设置单个账号的中继限速。留空恢复全局默认。变更会使现有中继连接重新认证，建议避开大文件传输。多台设备共享账号额度，节点另有本地硬上限。上行和下行分别计速，局域网及公网直连不经过该限速器。

## 登录方式与账号绑定

在设备中心的环境变量中设置 `RUXHOP_PUBLIC_URL=https://center.example.com/`。以下登录方式可以独立开通。将示例域名换为浏览器和客户端都能访问且证书受信任的 HTTPS 地址，如有端口请一并保留。每个平台需登记自己的完整回调地址。

| 登录方式 | 应用设置 | 回调地址 | 设备中心环境变量 |
| --- | --- | --- | --- |
| Linux DO | [Linux DO Connect](https://wiki.linux.do/Community/LinuxDoConnect) | `https://center.example.com/v1/oauth/callback` | `RUXHOP_LINUXDO_CLIENT_ID` 和 `RUXHOP_LINUXDO_CLIENT_SECRET` |
| GitHub | [GitHub OAuth App](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps) | `https://center.example.com/v1/oauth/github/callback` | `RUXHOP_GITHUB_CLIENT_ID` 和 `RUXHOP_GITHUB_CLIENT_SECRET` |
| Google | [Google OAuth Web 应用](https://developers.google.com/identity/protocols/oauth2/web-server) | `https://center.example.com/v1/oauth/google/callback` | `RUXHOP_GOOGLE_CLIENT_ID` 和 `RUXHOP_GOOGLE_CLIENT_SECRET` |

Google 登录请求 `openid profile`，以 Google 返回的 `sub` 识别账号。网页和原生客户端共用设备中心回调。官方默认地址为 `https://app.ruxhop.com/v1/oauth/google/callback`，路径末尾没有斜线。原生客户端的本地端口仅用于浏览器返回登录结果。

修改后重新创建中心容器，使新环境变量生效。`GET /v1/oauth/options` 返回已启用的登录方式。应用密钥只保存在服务端。登录通过提供方的固定用户 ID 识别身份，不申请仓库读写权限。反向代理应保留 Cookie、回调路径和查询参数，禁止缓存 `/v1/oauth/`，并避免记录授权码、认证头和请求体。

- **桌面端**。测试包不预置站点，用户首次进入登录页时填写设备中心地址。发布方可在打包前设置 `VITE_RUXHOP_PUBLIC_URL`。使用系统浏览器授权后，浏览器把短期票据送回仅监听 `127.0.0.1` 的随机端口，发起登录的应用用随机校验值换取一次授权。取消或超时后监听自动结束。如果浏览器运行在另一台设备上，请使用下方的授权码方式。
- **网页端**。从首页进入「登录设备中心」，选择登录方式，授权后回到原标签页。请保留该站点的会话存储和安全 Cookie。未勾选「记住这台设备」时，授权只保留一小时。
- **绑定账号**。在已登录的常用设备上打开设置，选择「登录方式」中尚未绑定的平台。完成浏览器授权并核对第三方 ID 后，点击「确认绑定」。同一账号每个平台最多绑定一个身份。另一个平台如果已经单独登录并建立设备组，系统会拒绝合并。升级自 0.5.0 时原有 Linux DO 身份保持原账号，升级期间尚未完成的授权请重新发起。
- **授权码**。打开中心的 `/?login` 选择登录方式，生成两分钟内有效的单次授权码和二维码。Windows、macOS、iPhone 可使用授权入口，Linux 执行 `ruxhop login --grant`。没有配置第三方应用时仍可使用账号密码登录，或从常用设备授权其他设备。

## 贡献一个节点

启动 `deploy/relay` 的 Compose 服务或直接运行 `ruxhop-relay`，即启用共享节点。节点向选定的设备中心注册并上报状态，由该中心向账号分配中继。

| 部署场景 | 入口与配置 |
| --- | --- |
| 个人或组织内部使用私有中继 | 按[私有设备中心指南](README.md)启动 `center/compose.yaml`。内置中继由自己的设备中心管理，`NODE_CENTER` 只作用于共享节点进程。 |
| 贡献节点到 RuxHop 官方共享池 | 启动共享节点时，`NODE_CENTER` 可以填 `https://app.ruxhop.com/`，也可以省略或留空。Compose 和直接通过环境变量运行都使用这一默认值。 |
| 自建共享池 | 按[运营公共中心](#运营公共中心)启用共享池，让各节点的 `NODE_CENTER` 明确指向你的中心 HTTPS 地址，并使用该中心签发的邀请码。 |

1. 准备节点的公网 HTTPS 地址。反向代理将 `/relay`、`/ping` 和 `/generate_204` 转发到节点的本机端口（默认 `3340`），并为 `/relay` 启用 WebSocket 升级。
2. 请选定设备中心的管理员在 `/?pool` 管理页，按该节点的公网地址签发邀请码。邀请码须在 15 分钟内激活，同一个节点地址用于邀请和注册。
3. 在仓库的 `deploy/relay` 目录，从 [`.env.example`](../deploy/relay/.env.example) 创建独立的 `.env`。用 `openssl rand -hex 32` 生成节点凭证，并保存到 `NODE_TOKEN`。

   ```dotenv
   NODE_CENTER=https://app.ruxhop.com/
   NODE_URL=https://relay.example.com/
   NODE_INVITATION=<设备中心签发的邀请码>
   NODE_TOKEN=<本机生成的节点凭证>
   ```

4. 在同一目录启动节点并查看日志。

   ```sh
   docker compose up -d --build
   docker compose logs --tail 30 relay
   ```

   首次启动会用邀请码向选定中心注册。看到 `RuxHop relay ... ready` 后，在中心管理页核对节点是否在线。节点每 15 秒向同一个中心报告连接数和用量。

激活后可从配置中移去 `NODE_INVITATION`。保留 `NODE_TOKEN` 和计量卷，重启时使用同一凭证。节点停止共享可执行 `docker compose stop relay`。凭证遗失或泄漏时，请管理员撤销节点，重新邀请并生成新凭证。一个节点凭证只运行一个进程。

| 参数 | 含义 |
| --- | --- |
| `NODE_CONNECTIONS` | 连接硬上限，含握手中的连接，至少 2 |
| `NODE_MBPS` | 节点各方向合计速率上限，单位 Mbps |
| `NODE_MONTHLY_GIB` | UTC 自然月出口额度，0 为不限制。示例配置 100 GiB |
| `NODE_PORT` | 反向代理使用的回环端口 |
| `NODE_LEDGER` | 裸机部署的计量文件位置，容器默认保存在独立持久卷 |

计量按中继发送的二进制消息长度统计，实际网卡账单还包含 TLS、TCP 等开销。节点提前持久化约 1 MiB 的额度，重启时未使用的预留量也会计入用量。存储不可写时转发会失败。管理页显示节点上报的统计值，不适合用作结算凭证。

### 准入和故障处理

- 默认使用官方中继。常用设备可在账号设置中打开「允许社区中继」。Linux 使用 `ruxhop config set pool on`，关闭用 `off`。此选择影响整个账号。
- 节点每 15 秒上报状态。中心按可用性、区域偏好、连接占用和已分配账号排序。每个新账号预估两个连接，实际数量由节点硬限制。连接建立时先验证 Iroh v3 签名与服务地址，再由中心校验该设备是否属于已分配账号。已有连接每 30 秒复验。
- 「停止分配」保留仍在续约的账号。需要立即下线时选择「暂停」或「撤销」。暂停可恢复，撤销需要重新邀请。心跳超过 45 秒、暂停或月额度耗尽时，在下一次名单同步中重新分配，优先其他可用社区中继，最后回到官方中继。官方中继也不可用时无法保证中继传输，不会改用陌生公共节点。
- 正在传输时暂缓常规切换。断线重连可能需要手动重试文件，不能保证无缝迁移。需要中心鉴权的已连接节点在复验失败时会断开。限制和状态上报不会作用于其他独立部署的私有中继。

## 扩展与验证

多个中心进程必须共享 PostgreSQL、Redis、外部地址及密钥。数据库保存分配、邀请码摘要和登录状态，Redis 保存短期签名随机数与登录频率。启用 Redis 后，缓存不可用时相关请求会返回 503。不要对同一数据库混用启用和禁用 Redis 的中心进程。SQLite 适合单机私有部署。多主机部署需另外配置数据库、缓存的认证、备份与内网隔离。

在受信任的 HTTPS 反向代理上覆盖外部传入的客户端 IP 头，将 `FORWARDED_ALLOW_IPS` 设为中心看到的可信代理地址。未正确配置时，不同用户可能共用代理 IP 的登录频率限制。检查日志和监控时避免记录用户凭证。

在 `center` 目录执行 `uv run --frozen python -m pytest -q`。安装 Rust 后再执行 `uv run --frozen python -m pytest tests/relay_smoke.py -q`，用隔离的数据库、回环 HTTP 入口和真实 Iroh 客户端验证注册、账号隔离、流量上报及撤销。测试不访问已部署节点。

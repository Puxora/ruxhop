# RuxHop 设备中心 0.5.12

[English](README.en-US.md) · [AGPL-3.0 许可证](../LICENSE.zh-CN.md)

设备中心提供 Web、账号、一次性授权、设备名单和撤销。收发两端需要同时在线。中继转发加密数据，设备中心不暂存文件。首次部署或升级时请同步更新桌面端、设备中心和 Web。旧客户端可能继续连接公共中继，与私有端点无法互通。

## 公共中心与社区中继

面向多账号运营时，请使用 [公共中心与共享中继指南](POOL.md) 和 `compose.public.yaml`。该部署包含 PostgreSQL 和 Redis，支持可选的 Linux DO、GitHub 和 Google 登录、账号限速和独立节点管理。下文两种私有部署默认不加入共享池。

## 选择部署方式

同一个发布包内有两个可独立运行的 Compose 文件，选择一个即可。使用 Docker Compose 2.24 或更高版本。两种方式都默认监听 `127.0.0.1:8096`，共用 `directory` 数据卷。配置示例见 `.env.example`。

| 选择 | 启动的服务 | 账号设备使用的中继 |
| --- | --- | --- |
| `compose.yaml` | 设备中心、独立的 Iroh 中继和 Nginx 网关 | 使用访问中心的同一 HTTPS 域名和端口。适合家庭服务器和手机跨网传输 |
| `compose.no-relay.yaml` | 仅设备中心，包含 Web | 默认使用 Iroh 公共中继。可在 `.env` 设置 `RUXHOP_RELAY_URL=https://relay.example.com/` 指向另一台兼容的中继 |

带中继版使用 [Iroh 官方镜像](https://docs.iroh.computer/iroh-services/relays/self-hosted)。网关将 `/relay`、`/ping` 和 `/generate_204` 交给独立中继，其余请求交给中心。中继在新连接建立时向中心核验设备公钥，只接纳仍有效的已登记设备。内部核验路径不对公网开放。已连设备的收发仍受客户端名单和授权期限约束。

中心指定中继后，新版账号设备不使用公共查址或自动切回公共中继。桌面端之间仍可直连。公网中继故障时，依赖中继的网页无法收发。精简版的外部中继地址只接受 HTTPS 源地址，不能包含用户名、密码、额外路径或查询参数。外部中继的准入策略由其运营者控制。[公共中继有连接限速](https://docs.iroh.computer/relays/rate-limiting)。

## 首次安装

从项目源码开始时，先按[本地构建指南](../website/src/content/docs/zh-CN/security.md)配置工具链，再在仓库根目录运行以下命令。脚本会把构建好的网页复制到 `center/web`。如果使用已经包含 `web/index.html` 的自有部署包，可从包内的 Compose 目录开始。

```sh
npm ci
npm run wasm
npm run build
node scripts/center-web.mjs
cd center
```

如需改端口或指定域名，首次安装时将 `.env.example` 复制为 `.env`。已有配置请保留。带中继版建议设置 `RUXHOP_PUBLIC_URL=https://files.example.com:8443/`，替换成用户实际访问的公网地址，包含非标准端口并保留末尾斜线。此配置用于 Iroh v3 的地址校验。留空可使用兼容握手，客户端仍连接同源中继。所有设备应使用同一个站点地址。

### 方案一　带自建中继

```sh
docker compose build center
docker compose run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose up -d
docker compose ps
curl --fail http://127.0.0.1:8096/health
curl --fail http://127.0.0.1:8096/ping
```

### 方案二　不带自建中继

```sh
docker compose -f compose.no-relay.yaml build center
docker compose -f compose.no-relay.yaml run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose -f compose.no-relay.yaml up -d
docker compose -f compose.no-relay.yaml ps
curl --fail http://127.0.0.1:8096/health
```

创建账号时输入两遍密码，长度为 12 到 256 个字符。用户名只允许英文字母、数字、点、短横线和下划线。没有默认密码或开放注册。再次执行 init 可创建其他独立账号。同名账号不会被覆盖。admin 也是普通的私有账号。已有账号升级或切换时跳过 init。

## 保留数据切换两种部署

先等传输结束，备份原数据卷和配置。使用同一目录和相同的 Compose 项目名。原来通过 `-p` 指定项目名的，以下命令也要沿用。不要使用 `down -v`，也不要同时启动两份配置。切换会短暂断开连接。

从带中继版切换到精简版。在当前项目目录执行以下两条命令。

```sh
docker compose down
docker compose -f compose.no-relay.yaml up -d --build
```

从精简版或旧版单容器部署切换到带中继版。先检查外层 HTTPS 代理支持 WebSocket。

```sh
docker compose -f compose.no-relay.yaml down
docker compose up -d --build
```

## 外部 HTTPS 入口

[本机网页](http://127.0.0.1:8096/) 仅供回环测试。手机和其他电脑使用受信任的 HTTPS 域名。把整个站点根路径转发到上述入口。保留 Host、请求正文、Content-Length 和 WebSocket 升级头。无需额外公开中继或数据库端口。外层反代如果位于其他主机或容器内，需要先安排能访问此入口的受保护网络。

以下示例适用于同一主机上的 Nginx。在 `http` 块中定义一次变量。

```nginx
map $http_upgrade $ruxhop_connection {
    default upgrade;
    ''      close;
}
```

把以下内容放在已有证书的 HTTPS `server` 块内。按实际的 `RUXHOP_PORT` 调整上游端口。

```nginx
location / {
    proxy_pass http://127.0.0.1:8096;
    proxy_http_version 1.1;
    proxy_set_header Host $http_host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection $ruxhop_connection;
    proxy_read_timeout 1h;
    proxy_send_timeout 1h;
    proxy_buffering off;
    proxy_cache off;
    add_header X-Content-Type-Options nosniff always;
    add_header Referrer-Policy no-referrer always;
}
```

使用独立域名。不要混放不受信任的脚本、服务端源码、数据库或环境配置。不要把请求正文和授权码写入日志。建议在外部代理上按真实客户端来源限制登录频率。应用内有单进程来源限流，共用代理地址的客户端可能共享配额。

## 确认实际线路

1. 从外网访问 `https://你的域名/health`。带中继版额外检查 `/ping` 返回 HTTP 200。两个检查只说明服务可达，仍需实际传文件验证升级握手、设备准入和数据通路。
2. 新版桌面打开「互联网互传」，手机刷新 Web 或重新打开 PWA，双方登录同一中心。已有设备等下一次名单同步。手机保持前台，向手机发一个文件，桌面显示「自建加密中继」即可确认。原生设备之间显示直连也正常。
3. 如果网页能打开但文件无法到达，检查 `docker compose logs --tail 60 gateway relay center`、证书、域名和端口是否一致。外层代理需要允许 `/relay` 的 WebSocket 升级，成功握手通常返回 HTTP 101。中继转发速度受两端链路、服务器上行、延迟和设备性能影响。
4. 设备名单约每 15 秒同步一次。已连接设备的文件请求、取消和剪贴板分别走实时数据流。手机浏览器在锁屏或切到后台后可能暂停，回到前台时客户端会主动同步。

## 使用设备

1. 首台电脑在首页或设置点「登录设备中心」，填写中心地址、账号、密码和设备名。跨网络收发或向网页传输时，电脑需要开启「互联网互传」。
2. 后续设备可在对应的设备中心输入 9 位连接码，或者扫描常用设备生成的二维码。两台设备核对屏幕上显示的数字，再由发码设备批准。连接码有效期为 120 秒，限成功加入一次。自建中心可通过扫码带入地址，网页需要能访问签发连接码的设备中心。
3. 在自己控制的手机上勾选「记住这台设备」，可以管理其他设备，刷新后可恢复。浏览器使用 IndexedDB 保留密钥及名单，清除站点数据会丢失该身份。未勾选时仅有 1 小时收发权限，关页后要重新登录。一次性授权码会把设备加入当前账号，只发给自己的可信设备。它可以看到同账号设备并参与互传。指定私有中继时不提供匿名访客邀请。仅使用本地设备组或默认公共中继时，可单独邀请访客，访客只能与批准它的电脑互传。
4. 「…」可以改名或移除设备。退出账号会注销当前设备。Windows 会恢复之前的本地设备组和历史记录，原有组的权限仍然独立存在。丢失设备时要在所有使用过的设备组中移除它。

## 数据、备份与恢复

默认数据库为 SQLite，文件为 `data/ruxhop.db`。数据卷 `directory` 挂载到 `/app/data`。升级前先停止写入并备份整个数据目录，保留卷。带中继版升级使用 `docker compose up -d --build`。精简版升级使用 `docker compose -f compose.no-relay.yaml up -d --build`。将 `.env.example` 复制成 `.env` 可自定义配置。需要 PostgreSQL 时用 `postgresql+psycopg://` 格式配置 `RUXHOP_DATABASE_URL` 并创建独立数据库，生产环境按实际连接配置 TLS。切换数据库不会自动搬迁原数据。

当没有可用设备或密码忘记时，通过服务器控制台运行以下命令。精简版将命令开头改为 `docker compose -f compose.no-relay.yaml`。确认账号名后输入新密码，已有设备和未用授权码会全部撤销，之后逐台重新登录。

```sh
docker compose exec center .venv/bin/python manage.py reset admin
```

中心存储账号密码散列、设备公钥、名称、类型、注册标识、最近在线时间以及短期的防重放记录和授权码摘要。设备用本地 Ed25519 密钥签署请求。服务端可决定名单成员，必须信任中心和提供网页脚本的主机。服务端无法代替已登记设备的密钥建立该设备的传输连接。使用 HTTPS，保管好服务器权限和备份，及时安装更新。恢复旧数据库备份可能带回已撤销的设备，请检查名单。

客户端约每 15 秒同步一次。离线授权默认最多保留 24 小时，通过 `RUXHOP_LEASE_SECONDS` 在 60 到 86400 秒之间设置。已授权且名单互相包含的双方可在授权期内继续尝试连接。断网期间无法新增设备或及时获知撤销。服务器恢复后重新同步。授权过期时暂停传输。中心故障时网页需要已有资源缓存，Web 传输仍需联网使用中继。每个账号最多 48 台设备。

## 从源码运行服务

```sh
uv sync --frozen --python 3.12
uv run --frozen python manage.py init admin
uv run --frozen uvicorn main:app --host 127.0.0.1 --port 8096 --no-access-log
```

在 `center` 目录运行 `uv run --frozen python -m pytest -q` 验证账号隔离、签名、防重放、授权、撤销、过期和重置。测试使用临时数据库。

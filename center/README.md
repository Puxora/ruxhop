# RuxHop 设备中心 0.2.0

设备中心由一台独立的常在线主机运行。它提供网页登录、一次性授权、设备名单和撤销。A 关机时，C、D 仍可与中心同步，再通过 Iroh 相互传输。两端需要同时在线。中心不提供文件暂存。

首次部署请使用同一版本的 RuxHop 客户端、网页和设备中心。服务读取 `RUXHOP_` 前缀的环境变量，请根据 `.env.example` 设置新配置。默认数据库独立创建，账号需重新初始化。

## 用 Docker Compose 启动

使用含有 `web/index.html` 的设备中心发布包即可。如果从 Git 仓库构建，先在项目根目录运行 `npm ci`、`npm run build`，再运行 `node scripts/center-web.mjs` 将本次构建复制到 `center/web`。构建 WebAssembly 的工具要求见项目根目录说明。

进入含有 `compose.yaml` 的目录。使用 Docker Compose 2.24 或更高版本。

```sh
docker compose build
docker compose run --rm center .venv/bin/python manage.py init admin
docker compose up -d
curl --fail http://127.0.0.1:8096/health
```

创建时输入两遍密码，长度为 12 到 256 个字符。用户名可自选，仅允许英文字母、数字、点、短横线和下划线。请自行保存密码。没有默认密码和开放注册接口。再次执行 init 可创建隔离的其他账号。同名账号不会被覆盖。admin 也是普通的私有账号，服务器控制台持有建号和恢复权限。

默认仅在当前主机的 127.0.0.1:8096 监听。打开 [本机网页](http://127.0.0.1:8096/) 后点「登录设备中心」。如需从手机、其他电脑访问，请为容器前的反向代理绑定自己的 HTTPS 域名、受信证书和端口。整个站点根路径代理到该服务，包括网页、`/v1/` 和 `/health`，保留请求体和 Content-Length。不要将请求正文或授权码写入日志。代理与容器跨主机时请使用受保护的内部连接。使用独立域名，不要混放第三方脚本或不受信任的网页。

以下示例供同一主机的 Nginx 使用，放在已有的 HTTPS server 块内。替换原站点前备份旧配置。

```nginx
location / {
    proxy_pass http://127.0.0.1:8096;
    proxy_set_header Host $http_host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_cache off;
    add_header X-Content-Type-Options nosniff always;
    add_header Referrer-Policy no-referrer always;
}
```

不要将服务端源码、数据库或环境配置放进网站根目录。建议在反向代理上按真实客户端来源限制登录频率。应用内有单进程的来源限流，未配置受信代理时可能共用代理地址的配额。Windows 客户端使用与手机网页相同的 HTTPS 站点地址，仅填写源站和端口，无需路径。HTTP 仅供本机回环测试。

## 使用设备

1. 首台电脑在首页或设置点「登录设备中心」，填写中心地址、账号、密码和设备名。跨网络收发或向网页传输时，电脑需要开启「互联网互传」。
2. 后续设备可以直接用同一账号登录，也可以由任一常用设备点「授权新设备」。网页端用扫码按钮扫描，Windows 用「使用授权码登录」粘贴。核对站点后再确认登录。授权码等同一次登录资格，只给自己的设备，120 秒内限用一次。重新生成会使同一签发设备的旧码失效。
3. 在自己控制的手机上勾选「记住这台设备」，可以管理其他设备，刷新后可恢复。浏览器使用 IndexedDB 保留密钥及名单，清除站点数据会丢失该身份。未勾选时仅有 1 小时收发权限，关页后要重新登录。临时邀请仍单独保留，访客只能与批准它的电脑互传。
4. 「…」可以改名或移除设备。退出账号会注销当前设备。Windows 会恢复之前的本地设备组和历史记录，原有组的权限仍然独立存在。丢失设备时要在所有使用过的设备组中移除它。

## 数据、备份与恢复

默认数据库为 SQLite，文件为 `data/ruxhop.db`。数据卷 `directory` 挂载到 `/app/data`。升级前先停止写入并备份整个数据目录，保留卷。升级程序使用 `docker compose up -d --build`。将 `.env.example` 复制成 `.env` 可自定义配置。需要 PostgreSQL 时用 `postgresql+psycopg://` 格式配置 `RUXHOP_DATABASE_URL` 并创建独立数据库，生产环境按实际连接配置 TLS。切换数据库不会自动搬迁原数据。

当没有可用设备或密码忘记时，通过服务器控制台运行以下命令。确认账号名后输入新密码，已有设备和未用授权码会全部撤销，之后逐台重新登录。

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

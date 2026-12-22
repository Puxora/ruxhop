# 私有设备中心与共享中继池

私有设备中心基于 FastAPI 构建，提供账号认证、Web/PWA 页面、一次性授权、设备名单同步与远程撤销。**文件内容始终端到端直传或经密文中继，设备中心本身不暂存任何文件。**

## 两种私有部署方案

源码提供两份可独立运行的配置，需要 Docker Compose 2.24 或更高版本，默认监听 `127.0.0.1:8096`。

| 配置文件 | 包含服务 | 中继策略 |
| :--- | :--- | :--- |
| `compose.yaml` | 设备中心 + 独立 Iroh 中继 + Nginx 网关 | 使用同源 HTTPS 域名中继，适合家庭服务器与跨网互传 |
| `compose.no-relay.yaml` | 仅设备中心（含 Web） | 默认使用 Iroh 公共中继，或通过 `RUXHOP_RELAY_URL` 指定外部中继 |

## 首次部署（推荐带自建中继）

从源码开始时，先按[设备中心完整指南](https://github.com/Puxora/ruxhop/blob/main/center/README.md)构建网页并复制到 `center/web`。进入 `center` 目录后，将 `.env.example` 复制为 `.env`，设置 `RUXHOP_PUBLIC_URL=https://files.example.com/` 为实际使用的 HTTPS 地址，保留末尾斜线。然后启动带自建中继的设备中心。

```sh
docker compose build center
docker compose run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose up -d
curl --fail http://127.0.0.1:8096/health
curl --fail http://127.0.0.1:8096/ping
```

> 设备中心没有默认密码或开放注册。再次执行 `manage.py init <用户名>` 可创建其他相互隔离的独立账号。

## 公共设备中心与共享中继池

如需了解含 PostgreSQL 与 Redis 的 `compose.public.yaml`，参阅[共享中继指南](https://github.com/Puxora/ruxhop/blob/main/center/POOL.md)。

- 可单独启用 Linux DO、GitHub 或 Google 登录。桌面端使用系统浏览器授权，Linux CLI 可访问 `/?login` 获取两分钟有效的一次性授权内容，再运行 `ruxhop login --grant`。
- 账号默认只使用官方中继；桌面、网页与 Linux CLI 可自主选择开启 **允许社区中继**（Linux 命令：`ruxhop config set pool on`）。
- 中继带宽限速仅用于经过中继的流量。

对外提供商业托管服务的授权范围见[公开预览条款](/docs/preview-terms)。

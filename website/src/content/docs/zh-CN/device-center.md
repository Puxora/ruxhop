# 私有设备中心与共享中继池

私有设备中心基于 FastAPI 构建，提供账号认证、Web/PWA 页面、一次性授权、设备名单同步与远程撤销。**文件内容始终端到端直传或经密文中继，设备中心本身不暂存任何文件。**

## 两种私有部署方案

发布包内含两份独立的 Docker Compose 配置（需 Docker Compose 2.24+），均默认监听 `127.0.0.1:8096`：

| 配置文件 | 包含服务 | 中继策略 |
| :--- | :--- | :--- |
| `compose.yaml` | 设备中心 + 独立 Iroh 中继 + Nginx 网关 | 使用同源 HTTPS 域名中继，适合家庭服务器与跨网互传 |
| `compose.no-relay.yaml` | 仅设备中心（含 Web） | 默认使用 Iroh 公共中继，或通过 `RUXHOP_RELAY_URL` 指定外部中继 |

## 首次部署（推荐带自建中继）

将 `.env.example` 复制为 `.env`，建议配置 `RUXHOP_PUBLIC_URL=https://files.example.com/`（保留末尾斜线）用于 Iroh v3 地址校验，然后执行：

```sh
docker compose build center
docker compose run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose up -d
curl --fail http://127.0.0.1:8096/health
curl --fail http://127.0.0.1:8096/ping
```

> 设备中心没有默认密码或开放注册。再次执行 `manage.py init <用户名>` 可创建其他相互隔离的独立账号。

## 公共设备中心与共享中继池

面向多账号运营时，可使用 `compose.public.yaml`（集成 PostgreSQL 与 Redis）：

- 支持分别启用 **Linux DO** 与 **GitHub** OAuth 登录，桌面端通过系统浏览器授权后自动回跳；也可访问 `/?login` 获取两分钟有效的一次性授权码供 Linux CLI 登录（`ruxhop login --grant`）。
- 账号默认只使用官方中继；桌面、网页与 Linux CLI 可自主选择开启 **允许社区中继**（Linux 命令：`ruxhop config set pool on`）。
- 直连 P2P 流量不受中继带宽限速影响。

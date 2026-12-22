# Private Device Center & Shared Pool

The Private Device Center is built with FastAPI and provides account login, bundled Web/PWA hosting, one-time QR grants, roster sync, and device revocation. **File payloads never pass through the center API.**

## Deployment Profiles

Requires Docker Compose 2.24+ (binds `127.0.0.1:8096` by default):

| Compose File | Services | Relay Strategy |
| :--- | :--- | :--- |
| `compose.yaml` | Center + Private Iroh Relay + Nginx Gateway | Same-origin HTTPS relay; ideal for home servers and cross-network hops |
| `compose.no-relay.yaml` | Center + Web only | Uses default Iroh public relay or custom `RUXHOP_RELAY_URL` |

## First-Time Setup

Copy `.env.example` to `.env`, set `RUXHOP_PUBLIC_URL=https://files.example.com/` (keep the trailing slash), and run:

```sh
docker compose build center
docker compose run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose up -d
curl --fail http://127.0.0.1:8096/health
curl --fail http://127.0.0.1:8096/ping
```

## Public Center & Community Pool

Use `compose.public.yaml` (with PostgreSQL and Redis) for multi-tenant operation with **Linux DO** and **GitHub** OAuth sign-in. Accounts default to official relays; users can opt into community relays (`ruxhop config set pool on`), while direct P2P hops remain unthrottled.

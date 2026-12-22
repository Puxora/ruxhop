# Private Device Center & Shared Pool

The Private Device Center is built with FastAPI and provides account login, bundled Web/PWA hosting, one-time QR grants, roster sync, and device revocation. **File payloads never pass through the center API.**

## Deployment Profiles

Requires Docker Compose 2.24+ (binds `127.0.0.1:8096` by default):

| Compose File | Services | Relay Strategy |
| :--- | :--- | :--- |
| `compose.yaml` | Center + Private Iroh Relay + Nginx Gateway | Same-origin HTTPS relay; ideal for home servers and cross-network hops |
| `compose.no-relay.yaml` | Center + Web only | Uses default Iroh public relay or custom `RUXHOP_RELAY_URL` |

## First-Time Setup

From source, build the web client and populate `center/web` as described in the [device center guide](https://github.com/Puxora/ruxhop/blob/main/center/README.en-US.md). Then open the `center` directory, create `.env` from `.env.example`, and set `RUXHOP_PUBLIC_URL=https://files.example.com/` to your HTTPS origin with its trailing slash. Start the center and its relay as follows.

```sh
docker compose build center
docker compose run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose up -d
curl --fail http://127.0.0.1:8096/health
curl --fail http://127.0.0.1:8096/ping
```

## Public Center & Community Pool

The [shared relay guide](https://github.com/Puxora/ruxhop/blob/main/center/POOL.en-US.md) covers `compose.public.yaml` with PostgreSQL, Redis, and optional Linux DO, GitHub, or Google sign-in. Accounts use the official relay by default. Users can opt into community relays with `ruxhop config set pool on`. Relay limits apply to relayed traffic.

For the authorization needed to operate a commercial hosted service, see the [public preview terms](/docs/preview-terms).

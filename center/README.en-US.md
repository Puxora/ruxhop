# RuxHop Device Center 0.5.12

[简体中文](README.md) · [AGPL-3.0 license](../LICENSE)

A device center serves the web app and manages accounts, one-time authorizations, device lists, and revocation. Files transfer while both peers are online. A relay forwards encrypted data. For a new deployment or upgrade, use matching versions of the desktop client, device center, and web app.

For public-center evaluation and the community relay pool, see [Shared relays](POOL.en-US.md). That deployment uses PostgreSQL and Redis and supports Linux DO, GitHub, and Google sign-in, per-account rate limits, and node management. The private deployment profiles below run independently of the shared pool.

## Choose a deployment profile

Use Docker Compose 2.24 or later. Both profiles default to `127.0.0.1:8096` and use the same `directory` data volume. See [the environment example](.env.example).

| Profile | Services | Relay used by account devices |
| --- | --- | --- |
| `compose.yaml` | Device center, standalone Iroh relay, and Nginx gateway | Relay at the same HTTPS hostname and port as the center |
| `compose.no-relay.yaml` | Device center and web app | Iroh public relays by default, or a compatible relay set with `RUXHOP_RELAY_URL` |

The bundled relay profile uses the [Iroh relay image](https://docs.iroh.computer/iroh-services/relays/self-hosted). The gateway sends `/relay`, `/ping`, and `/generate_204` to the relay. The relay asks the center to verify that a connecting device's public key belongs to an active registration. Once connected, transfers follow the client's device list and authorization lease.

Native clients can connect directly when a center specifies a relay. Account devices use that relay for fallback, and browsers that rely on it need it to be available. When setting an external relay, use a compatible HTTPS origin with its port if needed. Supply only the origin, with no credentials, URL path, or query string. Each relay operator controls access to their node. [Iroh public relay rate limits](https://docs.iroh.computer/relays/rate-limiting)

## First-time setup

For a source install, prepare the [build toolchain](../website/src/content/docs/en-US/security.md) and run these commands from the repository root. The script copies the built web app into `center/web`. If you already have a deployment bundle containing `web/index.html`, start from its Compose directory.

```sh
npm ci
npm run wasm
npm run build
node scripts/center-web.mjs
cd center
```

Use `.env.example` as a starting point for port and domain settings. Keep any existing `.env`. For the bundled relay, set `RUXHOP_PUBLIC_URL` to the exact public URL your devices will use, including the trailing slash and any nonstandard port, for example `https://files.example.com:8443/`. Iroh v3 uses that URL for its handshake.

### With the bundled relay

```sh
docker compose build center
docker compose run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose up -d
docker compose ps
curl --fail http://127.0.0.1:8096/health
curl --fail http://127.0.0.1:8096/ping
```

### Device center only

```sh
docker compose -f compose.no-relay.yaml build center
docker compose -f compose.no-relay.yaml run --rm --no-deps center .venv/bin/python manage.py init admin
docker compose -f compose.no-relay.yaml up -d
docker compose -f compose.no-relay.yaml ps
curl --fail http://127.0.0.1:8096/health
```

Choose a password of 12 to 256 characters when prompted. Usernames can contain ASCII letters, numbers, periods, hyphens, and underscores. The `admin` example creates an ordinary private account. Run `init` again to create another separate account. For an upgrade with existing accounts, start the services with the existing volume and skip account initialization.

## Switch profiles and keep your data

Finish active transfers and back up the volume and configuration first. Use the same working directory and Compose project name, including the existing `-p` option if one was used. Keep the named volume during the switch. Running `down` followed by `up` briefly disconnects clients.

To switch from the bundled relay to a center-only deployment:

```sh
docker compose down
docker compose -f compose.no-relay.yaml up -d --build
```

To add the bundled relay, first check WebSocket support at your outer HTTPS proxy:

```sh
docker compose -f compose.no-relay.yaml down
docker compose up -d --build
```

## Public HTTPS endpoint

Use [the loopback site](http://127.0.0.1:8096/) for local testing. Phones and other computers connect over HTTPS using a certificate they trust. Forward the whole site to the center, keeping the host, request body, content length, and WebSocket upgrade headers. For a proxy on a different host or in another container, use a protected network that can reach the upstream.

For Nginx on the same machine, add this map once in the `http` block.

```nginx
map $http_upgrade $ruxhop_connection {
    default upgrade;
    ''      close;
}
```

Add the location to your existing HTTPS server block. Match the upstream port to `RUXHOP_PORT`.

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

Use a separate domain and keep configuration, server source, and database files outside publicly served directories. Omit request bodies and one-time authorization codes from proxy logs. Configure sign-in rate limits by the actual client address at the outer proxy.

## Verify the transfer path

1. From another network, check `https://your-domain.example/health`. For the bundled relay, also check that `/ping` returns HTTP 200. These checks confirm reachability. Send a file to verify the WebSocket handshake, device admission, and data path.
2. Enable Internet Transfer on the desktop. Refresh the web app or reopen the PWA, sign both clients in to the same center, and keep the phone's browser in the foreground. Send a file and look for the self-hosted relay label in the desktop connection details. Native peers can also choose a direct path.
3. If the web app loads and transfers fail, inspect `docker compose logs --tail 60 gateway relay center` and verify the certificate, hostname, and port. A successful WebSocket upgrade on `/relay` usually returns HTTP 101. Transfer speed depends on both devices and their paths to one another or to the relay.
4. Device lists synchronize roughly every 15 seconds. File requests, cancellation, and clipboard events for connected devices use live streams. Mobile browsers can pause while locked or backgrounded and refresh their state on return.

## Connect devices

1. On the first device, select **Sign in to Device Center** and enter the HTTPS address, account, password, and device name. Enable Internet Transfer on the desktop when transferring across networks or to the browser.
2. On the next device, use the 9-digit connection code at the corresponding device center or scan its QR code. A QR code can carry the self-hosted center address. Compare the confirmation digits on both devices before approving. The center's code is valid for 120 seconds and supports one successful join.
3. On your own phone, select **Remember This Device** to keep access across browser reloads. Browser keys and the roster are stored in IndexedDB. Clearing site data erases that browser identity. A temporary center login lasts one hour and the page must stay open. Only issue an account invitation to a device you trust to see the account roster.
4. Use the device menu to rename or remove a device. Signing out unregisters that client and restores its previous local device group. Remove a lost device from each group it joined.

For anonymous browser transfers, use an eligible temporary invitation from a local group or a center using the default public relay. A guest can transfer only with the approving device. Centers pinned to a private relay require registered devices.

## Data, upgrades, and recovery

The SQLite database defaults to `data/ruxhop.db`. The Compose volume `directory` is mounted at `/app/data`. Before upgrading, stop writes and back up that data directory. Run `docker compose up -d --build` for the bundled relay profile, or `docker compose -f compose.no-relay.yaml up -d --build` for the center-only profile. To use PostgreSQL, create a database and set `RUXHOP_DATABASE_URL` to a `postgresql+psycopg://` URL. Plan a data migration separately when changing databases.

Use the console to reset an account password and revoke existing registrations and unused authorization codes. For a center-only deployment, begin the command with `docker compose -f compose.no-relay.yaml`.

```sh
docker compose exec center .venv/bin/python manage.py reset admin
```

The center holds account records, device metadata, public keys, and short-lived authorization data. Trust the center administrator and the host that serves the web code, use HTTPS, and protect access and backups. Check device registrations after restoring a backup.

Offline authorization defaults to 24 hours. Set `RUXHOP_LEASE_SECONDS` to a value from 60 to 86400 seconds. Already authorized peers can try to connect within the lease and fetch authorization updates when they reach the center again. Transfers pause when authorization expires. Each account supports up to 48 devices.

## Run the service from source

In the `center` directory:

```sh
uv sync --frozen --python 3.12
uv run --frozen python manage.py init admin
uv run --frozen uvicorn main:app --host 127.0.0.1 --port 8096 --no-access-log
```

Run `uv run --frozen python -m pytest -q` in that directory to check the center using temporary test databases.

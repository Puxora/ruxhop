# Public Device Center and Shared Relays

[简体中文](POOL.md) · [Preview terms](../LICENSE)

The public center manages accounts and device rosters. Official and community relays forward encrypted transfers. A relay can run as a standalone service or alongside a private center with its own hostname, process, storage, and credentials. Independently hosted private centers run separately from the public pool.

Devices on the same account prefer direct connections. When they need a relay, the pool assigns an endpoint per account. A relay operator can observe connection IPs, device public keys, node-local account identifiers, traffic volume, and timing. Invite operators you trust and verify their public hostname and TLS endpoint. For sensitive transfers, choose the official relay or your own private center.

## Run a public center

1. Set up HTTPS origins for the center and relay, for example `https://center.example.com/` and `https://relay.example.com/`. Proxy the center to port 8096 and the official relay to port 3340. Forward WebSocket upgrades for `/relay` and serve `/ping` and `/generate_204` on the relay origin.
2. From the repository root, run `npm ci`, `npm run wasm`, `npm run build`, and `node scripts/center-web.mjs` to populate `center/web`. The [build guide](../website/src/content/docs/en-US/security.md) describes prerequisites. A deployment bundle with the web app already included can start at the next step.
3. Use a dedicated deployment directory and Compose project name. Configure `center/.env` using `.env.example`. Replace the sample credentials with distinct secrets, for example values generated separately with `openssl rand -hex 32`. Restrict the environment file to the deployment user.

```dotenv
RUXHOP_PUBLIC_URL=https://center.example.com/
RUXHOP_RELAY_URL=https://relay.example.com/
POSTGRES_PASSWORD=<database-password>
RUXHOP_POOL_ADMIN_TOKEN=<separate-admin-token>
RUXHOP_ACCOUNT_MBPS=4
WEB_CONCURRENCY=2
```

4. Run these commands from the `center` directory. The public profile uses a new PostgreSQL database. Initialize an account if needed, or enable sign-in from an identity provider.

```sh
docker compose -p ruxhop-public -f compose.public.yaml up -d --build
docker compose -p ruxhop-public -f compose.public.yaml ps
docker compose -p ruxhop-public -f compose.public.yaml exec center .venv/bin/python manage.py init example
```

5. Open `https://center.example.com/?pool` and enter the administrator token. Invite the official relay at the exact origin in `RUXHOP_RELAY_URL`, then invite community nodes as needed. Each invitation is valid for one specified origin and 15 minutes. Give it only to that operator. Restrict access to the management page and API at your proxy and exclude tokens, headers, cookies, bodies, and OAuth query strings from logs.
6. Set relay rate limits on the account page. Clear the field to use the global default. Changes cause existing relay connections to reauthenticate, so make them between transfers. An account's devices share the account rate, and each node has its own capacity limits. These limits apply to relayed transfers.

## Configure sign-in and bind accounts

Set `RUXHOP_PUBLIC_URL=https://center.example.com/`. Replace the sample origin with the trusted HTTPS URL browsers and clients use, including any port. Configure the full redirect URL with every provider you enable.

| Provider | Application settings | Redirect URL | Center variables |
| --- | --- | --- | --- |
| Linux DO | [Linux DO Connect](https://wiki.linux.do/Community/LinuxDoConnect) | `https://center.example.com/v1/oauth/callback` | `RUXHOP_LINUXDO_CLIENT_ID`, `RUXHOP_LINUXDO_CLIENT_SECRET` |
| GitHub | [GitHub OAuth app](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps) | `https://center.example.com/v1/oauth/github/callback` | `RUXHOP_GITHUB_CLIENT_ID`, `RUXHOP_GITHUB_CLIENT_SECRET` |
| Google | [Google OAuth web app](https://developers.google.com/identity/protocols/oauth2/web-server) | `https://center.example.com/v1/oauth/google/callback` | `RUXHOP_GOOGLE_CLIENT_ID`, `RUXHOP_GOOGLE_CLIENT_SECRET` |

Google uses `openid profile` and identifies accounts by its `sub` claim. The official callback is `https://app.ruxhop.com/v1/oauth/google/callback` with no trailing slash. The client loopback URL is for returning to a local native app only.

Recreate the center container after changing environment variables. `GET /v1/oauth/options` lists enabled providers. Keep OAuth secrets on the server. Preserve cookies, callback paths, and query strings through the proxy. Disable caching for `/v1/oauth/` and redact authorization data from logs.

- **Desktop**. Enter the center URL if it is not preconfigured. A publisher can set `VITE_RUXHOP_PUBLIC_URL` at build time. Browser sign-in returns to a short-lived listener on `127.0.0.1`. Use a one-time code if the browser is on another device.
- **Web**. Choose **Sign in to Device Center** and return to the same browser tab after authorization. A temporary sign-in is valid for an hour.
- **Bind another provider**. Open the sign-in methods in Settings on a signed-in device. Sign in with the new provider, verify the returned identity, and confirm the binding. An account can bind one identity per provider. Bind before signing in separately with another provider to keep one device list.
- **CLI or a different device**. Open `/?login` on a device with a browser. Use the provider to generate a one-time code with a two-minute expiry. On Linux use `ruxhop login --grant`. Password sign-in and authorization from a trusted device are also available.

## Contribute a relay

Starting the Compose service in `deploy/relay` or running `ruxhop-relay` directly enables shared relay mode. The node registers with its selected device center and reports its status so that the center can assign it to accounts.

| Deployment | Entry point and configuration |
| --- | --- |
| Private relay for personal or internal use | Follow the [private device center guide](README.en-US.md) and run `center/compose.yaml`. Your device center manages the bundled relay. `NODE_CENTER` applies only to the shared relay process. |
| Contribute to the official RuxHop pool | Start a shared relay and set `NODE_CENTER` to `https://app.ruxhop.com/`, omit it, or leave it blank. This default applies to both Compose and deployments configured directly through environment variables. |
| Run your own shared pool | Follow [Run a public center](#run-a-public-center). Set each node's `NODE_CENTER` to your own center's HTTPS origin and use an invitation issued by that center. |

1. Prepare a public HTTPS origin for the relay. Configure its reverse proxy to forward `/relay`, `/ping`, and `/generate_204` to the node's loopback port, which defaults to `3340`. Forward WebSocket upgrades for `/relay`.
2. Ask an administrator of the selected center to issue an invitation for the node's public origin from the `/?pool` console. Activate the invitation within 15 minutes and use the same origin in the invitation and the node configuration.
3. In the repository's `deploy/relay` directory, create a separate `.env` from [`.env.example`](../deploy/relay/.env.example). Generate the node credential with `openssl rand -hex 32` and save it as `NODE_TOKEN`.

   ```dotenv
   NODE_CENTER=https://app.ruxhop.com/
   NODE_URL=https://relay.example.com/
   NODE_INVITATION=<invitation issued by the device center>
   NODE_TOKEN=<credential generated on the node>
   ```

4. Start the node from the same directory and check its logs.

   ```sh
   docker compose up -d --build
   docker compose logs --tail 30 relay
   ```

   On its first start, the node registers with the selected center using its invitation. When the logs show `RuxHop relay ... ready`, confirm the node is online in the center's console. The node reports connections and usage to the same center every 15 seconds.

After activation, you can remove the used `NODE_INVITATION` from your configuration. Persist `NODE_TOKEN` and the ledger volume across restarts. Each token belongs to one process. Use `docker compose stop relay` to stop contributing. If a token is lost or exposed, ask the administrator to revoke the node and issue a new invitation.

| Setting | Meaning |
| --- | --- |
| `NODE_CONNECTIONS` | Hard limit on concurrent connections, including handshakes, with a minimum of two |
| `NODE_MBPS` | Aggregate node throughput cap in Mbps |
| `NODE_MONTHLY_GIB` | Egress limit per UTC calendar month. Zero means unlimited |
| `NODE_PORT` | Loopback port for the reverse proxy |
| `NODE_LEDGER` | Metering file path for a native deployment. Containers use a persistent volume |

Metering counts relayed binary payloads. Network provider bills also include protocol overhead. The node reserves about 1 MiB in its ledger in advance and fails closed if the ledger cannot be written. Use the management statistics to observe the node, and use your provider's actual accounting for settlement.

### Admission and troubleshooting

- Accounts use the official relay by default. On a trusted device, enable or disable community relays for the account in Settings, or run `ruxhop config set pool on` or `ruxhop config set pool off` on Linux.
- Nodes report every 15 seconds. The center considers availability, preferred region, connection utilization, and account assignments. Each newly assigned account is budgeted for two connections, with the node's hard limit enforced separately. Admission verifies the connecting device belongs to an assigned account. Existing connections are rechecked every 30 seconds.
- **Stop assigning** allows existing assignments to renew. **Pause** or **Revoke** stops service for that node. Resuming a paused node can reuse its identity. Revoked nodes require a new invitation. After a missed heartbeat, pause, or exhausted budget, the next roster sync can assign another available community relay or the official relay.
- Normal reassignment waits for active transfers when possible. After a broken connection, a transfer may require a retry. A relay disconnects devices when its admission recheck fails.

## Scale and validate

Use the same PostgreSQL, Redis, external origins, and secrets for each center process. PostgreSQL stores assignments and authorizations. Redis stores short-lived replay and login-rate state. Keep the configuration consistent across processes sharing a database. For multiple hosts, configure authentication, backups, and private network access for the database and cache.

Have the trusted HTTPS proxy replace incoming client-IP headers, and set `FORWARDED_ALLOW_IPS` to the trusted proxy addresses as seen by the center. An incorrect configuration can make multiple users share a login rate limit. Keep user credentials out of logs and monitoring.

From `center`, run `uv run --frozen python -m pytest -q`. With Rust installed you can also run `uv run --frozen python -m pytest tests/relay_smoke.py -q`. The relay test uses a temporary database and loopback connections to verify registration, account isolation, traffic reporting, and revocation.

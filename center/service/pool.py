from hmac import compare_digest
from secrets import token_hex
from threading import Lock
from time import monotonic

from config.settings import settings
from core.errors import Problem
from model.pool import RelayNode, RelayPreference
from repository.directory import transaction
from utils.security import digest, now

HEARTBEAT_WINDOW = 45
ROUTE_TTL = 120
INVITE_TTL = 900
PUBLIC_CACHE_TTL = 30.0

_public_lock = Lock()
_public_cache: tuple[float, dict] | None = None


def _clear_public_cache():
    global _public_cache
    with _public_lock:
        _public_cache = None


def require_pool():
    if not settings.pool_enabled:
        raise Problem(404, "共享池未启用")


def bearer(header):
    if not header or not header.startswith("Bearer ") or len(header) > 520:
        raise Problem(401, "凭证无效")
    return header[7:]


def require_admin(header):
    require_pool()
    secret = settings.pool_admin_token
    if not secret or not compare_digest(
        bearer(header).encode(), secret.get_secret_value().encode()
    ):
        raise Problem(403, "无管理权限")


def invite(header, cmd):
    require_admin(header)
    token = token_hex(32)
    url = str(cmd.url)
    with transaction() as store:
        node = store.by_url(url)
        at = now()
        if not node:
            node = RelayNode(id=token_hex(16), url=url)
        elif node.state != "revoked" and (node.credential or node.invite_until > at):
            raise Problem(409, "该地址已经加入或正在等待激活")
        node.invitation = digest(token)
        node.invite_until = at + INVITE_TTL
        node.state = "pending"
        node.region = cmd.region
        node.label = cmd.label
        node.contributor = cmd.contributor
        node.contributor_url = cmd.contributor_url
        node.last = 0
        node.accepting = False
        store.save(node)
        _clear_public_cache()
        return {"id": node.id, "invitation": token, "expires": at + INVITE_TTL}


def enroll_node(cmd):
    require_pool()
    with transaction() as store:
        node = store.by_url(str(cmd.url))
        key = digest(cmd.credential)
        if node and node.credential == key:
            return {"id": node.id}
        if (
            not node
            or node.state != "pending"
            or node.invite_until <= now()
            or node.invitation != digest(cmd.invitation)
            or cmd.invitation == cmd.credential
        ):
            raise Problem(403, "邀请已失效或节点地址不符")
        if store.authenticate_node(key):
            raise Problem(409, "请为每个节点生成独立凭证")
        node.credential = key
        node.invitation = None
        node.state = "active"
        _clear_public_cache()
        return {"id": node.id}


def authenticate(store, header, lock=False):
    node = store.authenticate_node(digest(bearer(header)), lock=lock)
    if not node:
        raise Problem(403, "节点未授权")
    return node


def heartbeat(header, cmd):
    require_pool()
    with transaction() as store:
        node = authenticate(store, header, lock=True)
        node.last = now()
        node.connections = cmd.connections
        node.capacity = cmd.capacity
        node.mbps = cmd.mbps
        node.used_bytes = cmd.used_bytes
        node.quota_bytes = cmd.quota_bytes
        node.accepting = cmd.accepting
        return {"state": node.state}


def manage(header, cmd):
    require_admin(header)
    with transaction() as store:
        node = store.node(cmd.id, lock=True)
        if not node or node.state == "revoked":
            raise Problem(404, "节点不存在或已撤销")
        if cmd.action == "revoke":
            node.credential = None
            node.invitation = None
            node.state = "revoked"
            node.accepting = False
            node.connections = 0
            store.detach(node.id)
        elif node.state == "pending":
            raise Problem(409, "节点尚未激活")
        else:
            node.state = {"pause": "paused", "drain": "draining", "resume": "active"}[cmd.action]
        _clear_public_cache()
        return {"state": node.state}


def update_meta(header, cmd):
    require_admin(header)
    with transaction() as store:
        node = store.node(cmd.id, lock=True)
        if not node or node.state == "revoked":
            raise Problem(404, "节点不存在或已撤销")
        node.region = cmd.region
        node.label = cmd.label
        node.contributor = cmd.contributor
        node.contributor_url = cmd.contributor_url
        _clear_public_cache()
        return {
            "id": node.id,
            "region": node.region,
            "label": node.label,
            "contributor": node.contributor,
            "contributor_url": node.contributor_url,
        }


def healthy(node, at):
    return (
        node is not None
        and node.state in ("active", "draining")
        and node.last > at - HEARTBEAT_WINDOW
        and node.accepting
        and (not node.quota_bytes or node.used_bytes < node.quota_bytes)
    )


def overview(header):
    require_admin(header)
    at = now()
    with transaction(write=False) as store:
        routes = store.active_routes(at)
        nodes = store.nodes()
        return {
            **store.totals(at),
            "account_mbps": settings.account_mbps,
            "total_used_bytes": sum(n.used_bytes for n in nodes if n.state != "revoked"),
            "nodes": [
                {
                    "id": n.id,
                    "url": n.url,
                    "region": n.region,
                    "label": n.label or "",
                    "contributor": n.contributor or "",
                    "contributor_url": n.contributor_url or "",
                    "official": n.url == settings.relay,
                    "state": n.state,
                    "healthy": healthy(n, at),
                    "last": n.last,
                    "accounts": routes.get(n.id, 0),
                    "connections": n.connections,
                    "capacity": n.capacity,
                    "mbps": n.mbps,
                    "used_bytes": n.used_bytes,
                    "quota_bytes": n.quota_bytes,
                }
                for n in nodes
            ],
        }


def _public_node_state(node, at):
    if node.state == "paused":
        return "maintenance"
    if node.quota_bytes and node.used_bytes >= node.quota_bytes:
        return "quota_full"
    if node.last <= at - HEARTBEAT_WINDOW or not node.accepting:
        return "offline"
    if node.state == "draining":
        return "draining"
    return "online"


def _load_bucket(connections, capacity):
    if capacity <= 0:
        return "low", 0
    raw = min(100, max(0, round((connections / capacity) * 100)))
    rounded = min(100, int(round(raw / 5) * 5))
    if rounded >= 75:
        return "high", rounded
    if rounded >= 40:
        return "medium", rounded
    return "low", rounded


def public_status():
    require_pool()
    global _public_cache
    mono = monotonic()
    with _public_lock:
        if _public_cache and mono - _public_cache[0] < PUBLIC_CACHE_TTL:
            return _public_cache[1]

    at = now()
    with transaction(write=False) as store:
        nodes = [n for n in store.nodes() if n.state not in ("revoked", "pending")]
        items = []
        for n in nodes:
            is_healthy = healthy(n, at)
            load, load_percent = _load_bucket(n.connections if is_healthy else 0, n.capacity)
            items.append(
                {
                    "key": n.id[:8],
                    "label": n.label or "",
                    "region": n.region or "",
                    "official": n.url == settings.relay,
                    "contributor": n.contributor or "",
                    "contributor_url": n.contributor_url or "",
                    "state": _public_node_state(n, at),
                    "healthy": is_healthy,
                    "load": load,
                    "load_percent": load_percent,
                    "mbps": n.mbps,
                    "used_bytes": n.used_bytes,
                    "quota_bytes": n.quota_bytes,
                }
            )

        items.sort(key=lambda item: (not item["official"], not item["healthy"], -item["used_bytes"]))
        healthy_count = sum(1 for item in items if item["healthy"])
        total_count = len(items)
        official_count = sum(1 for item in items if item["official"])
        community_count = total_count - official_count
        regions = sorted({item["region"] for item in items if item["region"]})
        if total_count == 0 or healthy_count == 0:
            status_level = "offline"
        elif healthy_count == total_count:
            status_level = "operational"
        else:
            status_level = "degraded"

        payload = {
            "updated_at": at,
            "summary": {
                "status": status_level,
                "healthy_nodes": healthy_count,
                "total_nodes": total_count,
                "official_nodes": official_count,
                "community_nodes": community_count,
                "regions": regions,
                "total_mbps": sum(item["mbps"] for item in items if item["healthy"]),
                "total_used_bytes": sum(item["used_bytes"] for item in items),
                "total_quota_bytes": sum(item["quota_bytes"] for item in items),
            },
            "nodes": items,
        }

    with _public_lock:
        _public_cache = (mono, payload)
    return payload


def preference(store, username):
    pref = store.preference(username)
    if not pref:
        pref = RelayPreference(username=username, alias=token_hex(16))
        store.save(pref)
    return pref


def choose(store, pref, at):
    # Account is locked by the directory transaction. Serialize only new
    # reservations on a candidate, then check capacity again under its lock.
    routes = store.active_routes(at)

    def available(n):
        return (
            n.url != settings.relay
            and n.state == "active"
            and healthy(n, at)
            and max(n.connections, 2 * routes.get(n.id, 0)) + 2 <= n.capacity
        )

    def score(n):
        load = max(n.connections, 2 * routes.get(n.id, 0))
        return (
            bool(pref.region and n.region != pref.region),
            load / n.capacity,
            load / n.mbps,
            n.id,
        )

    candidates = sorted(filter(available, store.nodes()), key=score)
    if candidates:
        node = store.node(candidates[0].id, lock=True)
        routes = store.active_routes(at)
        if available(node):
            return node
    return None


def route(store, username, at, transferring=False):
    if not settings.pool_enabled:
        return {"relay": settings.relay}
    pref = preference(store, username)
    if pref.blocked:
        if pref.node_id or pref.until:
            pref.node_id = None
            pref.until = 0
        return {
            "relay": None,
            "pool": {
                "community": pref.community,
                "region": pref.region,
                "source": "official",
                "account_mbps": pref.rate_override or settings.account_mbps,
                "blocked": True,
            },
        }
    if transferring:
        pref.busy_until = at + HEARTBEAT_WINDOW
    current = store.node(pref.node_id) if pref.node_id else None
    hold_official = not current and pref.busy_until > at and pref.until > at
    if (
        not pref.community
        or pref.until <= at
        or not healthy(current, at)
        or current.url == settings.relay
    ):
        current = choose(store, pref, at) if pref.community and not hold_official else None
        target = current.id if current else None
        if pref.node_id != target:
            pref.node_id = target
            pref.alias = token_hex(16)
            pref.until = 0
    if pref.until < at + ROUTE_TTL // 2:
        pref.until = at + ROUTE_TTL
    return {
        "relay": current.url if current else settings.relay,
        "pool": {
            "community": pref.community,
            "region": pref.region,
            "source": "community" if current else "official",
            "account_mbps": pref.rate_override or settings.account_mbps,
            "blocked": False,
        },
    }


def authorize(header, cmd):
    require_pool()
    at = now()
    with transaction(write=False) as store:
        node = authenticate(store, header)
        device = store.get_device(cmd.endpoint)
        denied = Problem(403, "不允许接入此节点")
        if not healthy(node, at) or not device or (device.until and device.until <= at):
            raise denied
        pref = store.preference(device.username)
        if not pref or pref.blocked or pref.until <= at:
            raise denied
        if pref.node_id:
            if not pref.community or pref.node_id != node.id:
                raise denied
        elif node.url != settings.relay:
            raise denied
        return {"account": pref.alias, "mbps": pref.rate_override or settings.account_mbps}


def accounts(header, cmd):
    require_admin(header)
    with transaction(write=False) as store:
        rows = store.accounts(cmd.after, now(), 51, query=cmd.query, filter_mode=cmd.filter)
        page = rows[:50]
        identities = store.identities_for([row.username for row in page])
        return {
            "items": [
                {
                    "username": row.username,
                    "devices": row.devices,
                    "last_active": row.last_active or 0,
                    "mbps": row.rate_override,
                    "community": bool(row.community),
                    "blocked": bool(row.blocked),
                    "providers": identities.get(row.username, []),
                }
                for row in page
            ],
            "more": len(rows) > 50,
        }


def set_rate(header, cmd):
    require_admin(header)
    with transaction() as store:
        if not store.get_account(cmd.username, lock=True):
            raise Problem(404, "账号不存在")
        pref = preference(store, cmd.username)
        changed = False
        if "mbps" in cmd.model_fields_set and pref.rate_override != cmd.mbps:
            pref.rate_override = cmd.mbps
            changed = True
        if cmd.blocked is not None and bool(pref.blocked) != cmd.blocked:
            pref.blocked = cmd.blocked
            changed = True
            if cmd.blocked:
                pref.node_id = None
                pref.until = 0
        if changed:
            pref.alias = token_hex(16)
        return {
            "mbps": pref.rate_override or settings.account_mbps,
            "blocked": bool(pref.blocked),
        }

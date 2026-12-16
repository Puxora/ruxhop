from hmac import compare_digest
from secrets import token_hex

from config.settings import settings
from core.errors import Problem
from model.pool import RelayNode, RelayPreference
from repository.directory import transaction
from utils.security import digest, now

HEARTBEAT_WINDOW = 45
ROUTE_TTL = 120
INVITE_TTL = 900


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
        node.last = 0
        node.accepting = False
        store.save(node)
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
        return {"state": node.state}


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
        return {
            **store.totals(at),
            "account_mbps": settings.account_mbps,
            "nodes": [
                {
                    "id": n.id,
                    "url": n.url,
                    "region": n.region,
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
                for n in store.nodes()
            ],
        }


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
        if not pref or pref.until <= at:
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
        rows = store.accounts(cmd.after, now(), 51)
        return {
            "items": [
                {
                    "username": row.username,
                    "devices": row.devices,
                    "mbps": row.rate_override,
                    "community": bool(row.community),
                }
                for row in rows[:50]
            ],
            "more": len(rows) > 50,
        }


def set_rate(header, cmd):
    require_admin(header)
    with transaction() as store:
        if not store.get_account(cmd.username, lock=True):
            raise Problem(404, "账号不存在")
        pref = preference(store, cmd.username)
        if pref.rate_override != cmd.mbps:
            pref.rate_override = cmd.mbps
            pref.alias = token_hex(16)
        return {"mbps": cmd.mbps or settings.account_mbps}

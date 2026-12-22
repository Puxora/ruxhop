from secrets import randbelow, token_hex

from constants.limits import QR_LIFETIME
from core.errors import Problem
from model.connection import ConnectionInvite, ConnectionRequest
from schema.connection import (
    DecideConnection,
    GuestConnection,
    JoinConnection,
    ReadConnection,
    WatchConnection,
)
from schema.requests import Member
from utils.connection import guest_ticket

CREATE = "/v1/connection/create"
CREATE_GUEST = "/v1/connection/guest/create"
REQUEST = "/v1/connection/request"
READ = "/v1/connection/get"
PENDING = "/v1/connection/pending/get"
DECIDE = "/v1/connection/answer"

ACTIONS = {
    CREATE: Member,
    CREATE_GUEST: GuestConnection,
    REQUEST: JoinConnection,
    READ: ReadConnection,
    PENDING: WatchConnection,
    DECIDE: DecideConnection,
}


def expired():
    return Problem(404, "连接码无效或已过期", {"reason": "invite"})


def create(store, issuer, at, registration=None, code=None, ticket=None, purpose="account"):
    until = at + QR_LIFETIME
    for _ in range(8):
        invite = ConnectionInvite(
            id=token_hex(16),
            code=code or f"{randbelow(1_000_000_000):09d}",
            issuer=issuer,
            purpose=purpose,
            registration=registration,
            ticket=ticket,
            until=until,
        )
        if store.replace_connection_invite(invite):
            return {"code": invite.code, "expires": invite.until}
        if code:
            raise Problem(409, "连接码已被使用，请重新生成", {"reason": "connectionCodeBusy"})
    raise Problem(503, "暂时无法生成连接码，请稍后重试")


def create_guest(store, key, cmd, at):
    return create(
        store, key, at, code=cmd.code, ticket=guest_ticket(cmd.ticket, key),
        purpose="guest" if cmd.guest_only else "peer",
    )


def request(store, key, cmd, at):
    invite = store.connection_invite(cmd.code, lock=True)
    if not invite or not invite.available or invite.until <= at or invite.issuer == key:
        raise expired()
    if invite.ticket:
        if invite.purpose == "peer":
            return {"peer": True, "ticket": invite.ticket}
        return {"guest": True, **({"ticket": invite.ticket} if cmd.kind == "web" else {})}
    issuer = store.get_device(invite.issuer)
    if not issuer or issuer.registration != invite.registration or issuer.until:
        raise expired()
    pending = store.connection_for_device(invite.id, key)
    if pending is None:
        if len(store.pending_connections(invite.id)) >= 4:
            raise Problem(429, "正在处理其他加入请求，请稍后重试")
        pending = ConnectionRequest(
            id=token_hex(16),
            invite=invite.id,
            device=key,
            name=cmd.name,
            kind=cmd.kind,
            remember=cmd.remember,
            verify=f"{randbelow(1_000_000):06d}",
            until=invite.until,
        )
        store.save(pending)
    return {"request": pending.id, "verify": pending.verify, "expires": pending.until}


def read(store, key, cmd, at):
    pending = store.connection_request(cmd.request, lock=True)
    if not pending or pending.device != key or pending.until <= at:
        raise expired()
    if pending.state == "declined":
        raise Problem(403, "发码设备拒绝了加入请求", {"reason": "denied"})
    if pending.registration:
        device = store.get_device(key)
        if not device or device.registration != pending.registration or (device.until and device.until <= at):
            raise expired()
        return device
    invite = store.connection_by_id(pending.invite)
    if not invite or not invite.available or invite.until <= at:
        raise expired()
    return None


def owns(invite, issuer, at):
    return (
        invite
        and invite.until > at
        and invite.issuer == issuer.id
        and invite.registration == issuer.registration
        and not issuer.until
    )


def pending(store, issuer, code, at):
    invite = store.connection_invite(code)
    if not owns(invite, issuer, at) or not invite.available:
        raise expired()
    entries = store.pending_connections(invite.id)
    return [
        {"request": item.id, "name": item.name, "kind": item.kind, "verify": item.verify}
        for item in entries
        if item.until > at
    ]


def decide(store, issuer, cmd, at, enroll):
    entry = store.connection_request(cmd.request)
    if not entry or entry.until <= at:
        raise expired()
    invite = store.connection_by_id(entry.invite, lock=True)
    if not owns(invite, issuer, at):
        raise expired()
    entry = store.connection_request(cmd.request, lock=True)
    if entry.state == ("approved" if cmd.accept else "declined"):
        return
    if not invite.available or entry.state != "pending":
        raise expired()
    if not cmd.accept:
        entry.state = "declined"
        return
    device = enroll(store, entry.device, entry, at, issuer.username, issuer.login_provider)
    entry.registration = device.registration
    entry.state = "approved"
    entry.until = at + QR_LIFETIME
    invite.available = False

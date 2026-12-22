from secrets import token_hex

from pydantic import TypeAdapter, ValidationError
from sqlalchemy.exc import IntegrityError

from config.settings import settings
from constants.limits import (
    CLOCK_WINDOW,
    MAX_DEVICES,
    ONLINE_WINDOW,
    QR_LIFETIME,
    TEMPORARY_LIFETIME,
)
from core.errors import Problem
from model.tables import Account, Device, Grant, RegistrationReceipt
from repository.directory import transaction
from schema.identity import ConfirmLink
from schema.pool import Preference
from schema.requests import (
    Login,
    Member,
    Poll,
    Redeem,
    RegistrationStatus,
    Remove,
    Rename,
    Username,
    Watch,
)
from service import connections, identity, pool, providers
from service.presence import cursor, publish
from utils.security import check_password, digest, hasher, now, verify

ACTIONS = {
    "/v1/auth/login": Login,
    "/v1/auth/redeem": Redeem,
    "/v1/auth/registration/get": RegistrationStatus,
    "/v1/grant/create": Member,
    "/v1/oauth/link/confirm": ConfirmLink,
    "/v1/device/list": Poll,
    "/v1/device/watch": Watch,
    "/v1/pool/preference/update": Preference,
    "/v1/device/rename": Rename,
    "/v1/device/remove": Remove,
    **connections.ACTIONS,
}


def provision(username, password, reset=False):
    TypeAdapter(Username).validate_python(username)
    if not 12 <= len(password) <= 256:
        raise Problem(422, "密码长度须为 12 到 256 个字符")
    encoded = hasher.hash(password)
    with transaction() as store:
        existing = store.get_account(username, lock=True)
        if reset:
            if not existing:
                raise Problem(404, "账号不存在")
            store.clear_account(username)
            existing.password_hash = encoded
        elif existing:
            raise Problem(409, "账号已存在")
        else:
            store.save(Account(username=username, password_hash=encoded))


def enroll_device(store, key, cmd, at, username, login_provider, expected_password=None):
    account = store.get_account(username, lock=True) if username else None
    if not account or (expected_password is not None and expected_password != account.password_hash):
        raise Problem(401, "凭证无效或已过期")
    previous = store.get_device(key)
    if previous:
        if previous.username != username and (not previous.until or previous.until > at):
            raise Problem(409, "设备已绑定其他账号", {"reason": "deviceBound"})
        store.forget(previous)
    if len(store.list_devices(username, at)) >= MAX_DEVICES:
        raise Problem(409, "设备数已达上限", {"reason": "deviceLimit"})
    me = Device(
        id=key,
        username=username,
        name=cmd.name,
        kind=cmd.kind,
        registration=token_hex(16),
        login_provider=login_provider,
        last=at,
        until=0 if cmd.remember else at + TEMPORARY_LIFETIME,
    )
    store.save(me)
    return me


def enroll(store, key, cmd, at, encoded):
    if isinstance(cmd, Login):
        return enroll_device(store, key, cmd, at, cmd.username, "password", encoded)
    grant_digest = digest(cmd.token)
    grant = store.consume(grant_digest, at)
    if grant is None:
        raise Problem(401, "凭证无效或已过期")
    username, provider = grant
    me = enroll_device(store, key, cmd, at, username, provider)
    store.save(RegistrationReceipt(
        grant_digest=grant_digest,
        device_id=key,
        registration=me.registration,
        until=at + QR_LIFETIME,
    ))
    return me


def member(store, key, cmd, at):
    device = store.get_device(key)
    if device:
        store.get_account(device.username, lock=True)
        device = store.get_device(key)
    if (
        not device
        or device.registration != cmd.registration
        or (device.until and device.until <= at)
    ):
        raise Problem(403, "这台设备的授权已失效，请重新登录")
    returning = at - device.last >= ONLINE_WINDOW
    if isinstance(cmd, Watch):
        if cmd.announce:
            device.last = at
    elif at - device.last >= 5:
        device.last = at
    return device, returning


def provider_status(store, me):
    enabled = [key for key, active in providers.enabled().items() if active]
    if me.until or not enabled:
        return {}
    linked = store.providers(me.username)
    return {key: key in linked for key in enabled}


def identity_handles(store, me):
    enabled = {key for key, active in providers.enabled().items() if active}
    # A grant belongs to a specific sign-in. Linking a second identity on
    # another device must never replace the username for this registration.
    if me.login_provider:
        enabled.intersection_update({me.login_provider})
    if not enabled:
        return {}
    return {
        key: handle
        for key, handle in store.identities(me.username).items()
        if key in enabled and handle
    }


def roster(store, me, at, transferring=False):
    expiry = at + settings.lease_seconds
    if me.until:
        expiry = min(expiry, me.until)
    return {
        "account": me.username,
        "login_provider": me.login_provider,
        "registration": me.registration,
        "presence": cursor(me.username),
        "expires": expiry,
        "temporary": bool(me.until),
        "providers": provider_status(store, me),
        "identities": identity_handles(store, me),
        **pool.route(store, me.username, at, transferring),
        "members": [
            {
                "id": m.id,
                "kind": m.kind,
                "name": m.name,
                "last": m.last,
                "until": m.until,
                "online": at - m.last < ONLINE_WINDOW,
            }
            for m in store.list_devices(me.username, at)
        ],
    }


def registration_status(store, key, cmd, at):
    grant_digest = digest(cmd.token)
    # Check the unspent grant first. A concurrent redemption can commit between
    # these reads, so an absent grant is followed by a fresh receipt lookup.
    if store.grant_available(grant_digest, at):
        return {"pending": True}
    me = store.registered_device(grant_digest, key, at)
    if me is None:
        raise Problem(401, "授权无效或已过期，请重新登录")
    return roster(store, me, at)


def execute(store, key, cmd, path, at, encoded, changes):
    if not store.register_nonce(cmd.nonce, at, cmd.time + CLOCK_WINDOW + 1):
        raise Problem(409, "该请求已处理")
    if isinstance(cmd, (Login, Redeem)):
        me = enroll(store, key, cmd, at, encoded)
        changes.add(me.username)
        return roster(store, me, at)
    if isinstance(cmd, RegistrationStatus):
        return registration_status(store, key, cmd, at)
    if path == connections.REQUEST:
        return connections.request(store, key, cmd, at)
    if path == connections.READ:
        joined = connections.read(store, key, cmd, at)
        return roster(store, joined, at) if joined else {"pending": True}
    if path == connections.CREATE_GUEST:
        return connections.create_guest(store, key, cmd, at)
    me, returning = member(store, key, cmd, at)
    if path == connections.CREATE:
        if me.until:
            raise Problem(403, "请在常用设备上授权")
        return connections.create(store, me.id, at, registration=me.registration)
    if path == connections.PENDING:
        return {"requests": connections.pending(store, me, cmd.code, at)}
    if path == connections.DECIDE:
        connections.decide(store, me, cmd, at, enroll_device)
        if cmd.accept:
            changes.add(me.username)
        return {}
    if isinstance(cmd, Watch):
        if cmd.announce:
            changes.add(me.username)
        return me.username, cmd.cursor
    if returning or isinstance(cmd, Remove):
        changes.add(me.username)
    if path == "/v1/grant/create":
        if me.until:
            raise Problem(401, "请在常用设备上授权")
        token = token_hex(32)
        store.new_grant(
            Grant(
                digest=digest(token),
                username=me.username,
                issuer=key,
                login_provider=me.login_provider,
                until=at + QR_LIFETIME,
            )
        )
        return {"token": token, "expires": at + QR_LIFETIME}
    if isinstance(cmd, ConfirmLink):
        identity.confirm_link(store, me, cmd)
    if isinstance(cmd, Preference):
        pool.require_pool()
        if me.until:
            raise Problem(401, "请在常用设备上修改中继偏好")
        pref = pool.preference(store, me.username)
        if pref.busy_until > at:
            raise Problem(409, "账号有传输正在进行，稍后再试")
        if (pref.community, pref.region) != (cmd.community, cmd.region):
            pref.community, pref.region = cmd.community, cmd.region
            pref.until = 0
    if isinstance(cmd, Remove):
        other = store.get_device(cmd.target)
        if not other or other.username != me.username or (me.until and other.id != key):
            raise Problem(404, "设备不存在或无权管理")
        if isinstance(cmd, Rename):
            other.name = cmd.name
        else:
            store.forget(other)
            if key == cmd.target:
                return {}
    return roster(store, me, at, isinstance(cmd, Poll) and cmd.transferring)


def dispatch(packet, path):
    if not verify(packet, path):
        raise Problem(401, "设备签名无效")
    try:
        cmd = ACTIONS[path].model_validate_json(packet.body)
    except ValidationError:
        raise Problem(422, "请检查账号、密码长度和设备名称") from None
    at = now()
    if abs(at - cmd.time) > CLOCK_WINDOW:
        raise Problem(408, "请校准设备时间")
    encoded = None
    if isinstance(cmd, Login):
        with transaction(write=False) as store:
            account = store.get_account(cmd.username)
            encoded = account.password_hash if account else None
        if not check_password(encoded, cmd.password.get_secret_value()):
            raise Problem(401, "账号或密码无效")
    try:
        changes = set()
        with transaction() as store:
            result = execute(store, packet.id, cmd, path, at, encoded, changes)
        # Only announce commits. A watcher always re-reads the authenticated roster.
        for username in changes:
            publish(username)
        return result
    except IntegrityError:
        raise Problem(409, "设备或请求已存在") from None

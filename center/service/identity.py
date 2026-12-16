from secrets import compare_digest, token_hex

from sqlalchemy.exc import IntegrityError

from constants.limits import QR_LIFETIME
from core.errors import Problem
from model.identity import LinkedIdentity, OAuthFlow
from model.tables import Account, Grant
from repository.directory import transaction
from service import providers
from utils.security import digest, hasher, now

COOKIE = "__Host-ruxhop-login"


def device_binding(device):
    # A public device key survives sign-out. Bind consent to this enrollment only.
    if not device or device.until:
        # Do not disclose which device IDs are registered to an anonymous caller.
        return token_hex(32)
    return digest(f"{device.id}:{device.registration}")


def begin(cmd):
    state, binding = token_hex(32), token_hex(32)
    url = providers.authorization_url(cmd.provider, state, binding)
    with transaction() as store:
        store.sweep_sessions(now())
        device = store.get_device(cmd.link_device) if cmd.link_device else None
        store.save(
            OAuthFlow(
                digest=digest(f"start:{cmd.provider}:{state}:{binding}"),
                until=now() + 300,
                web=cmd.web,
                provider=cmd.provider,
                challenge=cmd.challenge,
                link_device=device_binding(device) if cmd.link_device else None,
                username=device.username if device and not device.until else None,
            )
        )
    return url, binding


def account_for(subject, handle=None):
    with transaction(write=False) as store:
        existing = store.identity(subject)
        if existing:
            existing_username = existing.username
            needs_handle = bool(handle) and existing.handle != handle
        else:
            existing_username = None
            needs_handle = False
    if existing_username:
        if needs_handle:
            with transaction() as store:
                record = store.identity(subject)
                if record:
                    record.handle = handle
        return existing_username
    # Keep the private password namespace separate, even on a matching display name.
    name = "user-" + token_hex(10)
    password_hash = hasher.hash(token_hex(32))
    try:
        with transaction() as store:
            store.save(Account(username=name, password_hash=password_hash))
            store.save(
                LinkedIdentity(
                    subject=subject,
                    username=name,
                    provider=subject.split(":")[0],
                    handle=handle,
                )
            )
        return name
    except IntegrityError:
        with transaction(write=False) as store:
            existing = store.identity(subject)
            if existing:
                return existing.username
        raise Problem(409, "账号创建失败，请重新登录") from None


def take(store, key):
    flow = store.take_flow(digest(key), now())
    if not flow:
        raise Problem(401, "授权无效或已过期，请重新登录")
    return flow


def issue(store, flow, stage, until):
    token = token_hex(32)
    store.save(
        OAuthFlow(
            digest=digest(f"{stage}:{token}"),
            provider=flow.provider,
            subject=flow.subject,
            handle=flow.handle,
            link_device=flow.link_device,
            username=flow.username,
            web=flow.web,
            challenge=flow.challenge,
            until=until,
        )
    )
    return token


def callback(provider, state, binding, code):
    if not binding or len(binding) != 64 or not binding.isascii():
        raise Problem(401, "登录请求无效，请重新登录")
    with transaction() as store:
        flow = take(store, f"start:{provider}:{state}:{binding}")
    destination = "complete"
    if flow.web:
        destination = "link" if flow.link_device else "web"
    if not code:
        return f"/?login={destination}&error=cancelled", None
    try:
        exchanged = providers.exchange(provider, code, binding)
        if isinstance(exchanged, tuple):
            flow.subject, flow.handle = exchanged
        else:
            flow.subject, flow.handle = exchanged, None
        if not flow.link_device:
            flow.username = account_for(flow.subject, flow.handle)
    except Problem:
        return f"/?login={destination}&error=failed", None
    with transaction() as store:
        receipt = issue(store, flow, "receipt", now() + QR_LIFETIME)
    return f"/?login={destination}", receipt


def complete(store, flow):
    if not providers.enabled().get(flow.provider):
        raise Problem(403, "此登录方式已停用")
    expiry = flow.until
    if flow.link_device:
        proof = issue(store, flow, "link", expiry)
        payload = {
            "proof": proof,
            "provider": flow.provider,
            "identity": flow.subject,
            "expires": expiry,
        }
        if flow.handle:
            payload["handle"] = flow.handle
        return payload
    if not flow.username or not store.get_account(flow.username, lock=True):
        raise Problem(401, "账号不可用")
    token = token_hex(32)
    store.new_grant(
        Grant(
            digest=digest(token),
            username=flow.username,
            issuer="oauth:" + token_hex(16),
            login_provider=flow.provider,
            until=expiry,
        )
    )
    return {"token": token, "expires": expiry, "provider": flow.provider}


def finish(receipt):
    if not receipt or len(receipt) != 64:
        raise Problem(401, "登录已过期")
    with transaction() as store:
        flow = take(store, f"receipt:{receipt}")
        if flow.challenge:
            ticket = issue(store, flow, "desktop", flow.until)
            return {"ticket": ticket, "challenge": flow.challenge}
        return complete(store, flow)


def collect(cmd):
    with transaction() as store:
        flow = take(store, f"desktop:{cmd.ticket}")
        if not flow.challenge or not compare_digest(flow.challenge, digest(cmd.verifier)):
            raise Problem(401, "请返回发起登录的客户端")
        return complete(store, flow)


def confirm_link(store, device, cmd):
    if device.until or not providers.enabled().get(cmd.provider):
        raise Problem(401, "请在常用设备上绑定已启用的登录方式")
    flow = take(store, f"link:{cmd.proof}")
    if (
        flow.link_device != device_binding(device)
        or flow.username != device.username
        or flow.provider != cmd.provider
    ):
        raise Problem(401, "请在发起授权的设备上确认绑定")
    if store.identity(flow.subject) or flow.provider in store.providers(device.username):
        raise Problem(409, "此登录方式已绑定，无法合并设备组")
    store.save(
        LinkedIdentity(
            subject=flow.subject,
            username=device.username,
            provider=flow.provider,
            handle=flow.handle,
        )
    )

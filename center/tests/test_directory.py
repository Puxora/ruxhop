import base64
import json
import tomllib
from pathlib import Path
from secrets import token_hex
from types import SimpleNamespace

import pytest
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from fastapi.testclient import TestClient
from sqlalchemy import create_engine

import repository.directory as repo
from config.settings import Settings, settings
from main import app
from service.accounts import provision
from utils.security import now


@pytest.fixture
def hub(tmp_path, monkeypatch):
    engine = create_engine("sqlite:///" + str(tmp_path / "test.db"))
    monkeypatch.setattr(repo, "engine", engine)
    monkeypatch.setattr(app, "middleware_stack", None)
    with TestClient(app) as client:
        for user in ("test", "other"):
            provision(user, "example-test-password")
        yield client
    engine.dispose()


def test_health_matches_release(hub):
    manifest = Path(__file__).resolve().parents[1] / "pyproject.toml"
    version = tomllib.loads(manifest.read_text(encoding="utf-8"))["project"]["version"]
    assert hub.get("/health").json()["data"]["version"] == version


class Client:
    def __init__(self, hub):
        self.hub = hub
        self.key = Ed25519PrivateKey.generate()
        self.id = self.key.public_key().public_bytes_raw().hex()
        self.registration = None

    def packet(self, path, **params):
        params = {"time": now(), "nonce": token_hex(16), **params}
        if self.registration and not path.startswith("/v1/auth"):
            params["registration"] = self.registration
        body = json.dumps(params)
        signature = self.key.sign(f"RuxHop/center/1\0{path}\0{body}".encode()).hex()
        return {"body": body, "id": self.id, "signature": signature}

    def call(self, path, expected_code=0, **params):
        response = self.hub.post(path, json=self.packet(path, **params))
        result = response.json()
        assert set(result) == {"code", "message", "data"}
        assert result["code"] == expected_code, result["message"]
        assert response.headers["cache-control"] == "no-store"
        if expected_code == 0 and path.startswith("/v1/auth") and "registration" in result["data"]:
            self.registration = result["data"]["registration"]
        return SimpleNamespace(**result["data"])

    def login(self, name, username="test", code=0, **extra):
        return self.call(
            "/v1/auth/login",
            code,
            username=username,
            password="example-test-password",
            name=name,
            kind="desktop",
            **extra,
        )


def test_sync_equal_rights_and_remove(hub):
    a, b, c, d = (Client(hub) for _ in range(4))
    for peer, name in zip((a, b, c), "ABC"):
        peer.login(name)
    grant = b.call("/v1/grant/create")
    d.call("/v1/auth/redeem", token=grant.token, name="D", kind="web")
    members = c.call("/v1/device/list").members
    assert {m["name"] for m in members} == set("ABCD")
    assert all("registration" not in m and "password" not in m for m in members)
    d.call("/v1/device/rename", target=c.id, name="工作站")
    assert "工作站" in {m["name"] for m in c.call("/v1/device/list").members}
    c.call("/v1/device/remove", target=d.id)
    d.call("/v1/device/list", 403)
    Client(hub).call("/v1/auth/redeem", 401, token=grant.token, name="late", kind="web")
    assert len(b.call("/v1/device/list").members) == 3


def test_short_connection_requires_issuer_approval_and_keeps_a_device_bound_receipt(hub):
    issuer, observer, newcomer, other = (Client(hub) for _ in range(4))
    issuer.login("Desktop")
    observer.login("Phone")
    invitation = issuer.call("/v1/connection/create")
    assert len(invitation.code) == 9 and invitation.code.isascii() and invitation.code.isdigit()
    params = {"code": invitation.code, "name": "New phone", "kind": "phone"}
    request = newcomer.call("/v1/connection/request", **params)
    assert newcomer.call("/v1/connection/request", **params).request == request.request
    assert newcomer.call("/v1/connection/get", request=request.request).pending
    assert len(observer.call("/v1/device/list").members) == 2
    other.call("/v1/connection/get", 404, request=request.request)
    observer.call("/v1/connection/answer", 404, request=request.request, accept=True)
    assert issuer.call("/v1/connection/pending/get", code=invitation.code).requests == [{
        "request": request.request, "name": "New phone", "kind": "phone", "verify": request.verify,
    }]
    issuer.call("/v1/connection/answer", request=request.request, accept=True)
    issuer.call("/v1/connection/answer", request=request.request, accept=True)
    approved = newcomer.call("/v1/connection/get", request=request.request)
    assert newcomer.call("/v1/connection/get", request=request.request).registration == approved.registration
    assert newcomer.id in {m["id"] for m in observer.call("/v1/device/list").members}
    other.call("/v1/connection/request", 404, **params)


def test_guest_code_preserves_guest_flow_and_removes_private_addresses(hub):
    host, guest = Client(hub), Client(hub)
    payload = {"owner": host.id, "nonce": "ab" * 24, "hints": ["192.168.1.2:3000"]}
    encoded = base64.urlsafe_b64encode(json.dumps(payload).encode()).decode().rstrip("=")
    code = "123456789"
    guest.call("/v1/connection/guest/create", 422, code=code, ticket="ruxhop:1:" + encoded)
    host.call("/v1/connection/guest/create", code=code, ticket="ruxhop:1:" + encoded)
    lookup = guest.call("/v1/connection/request", code=code, name="Guest", kind="web")
    assert lookup.guest
    stripped = lookup.ticket.removeprefix("ruxhop:1:")
    decoded = json.loads(base64.urlsafe_b64decode(stripped + "=" * (-len(stripped) % 4)))
    assert decoded == {**payload, "hints": []}
    native_lookup = guest.call("/v1/connection/request", code=code, name="Guest", kind="desktop")
    assert native_lookup.guest and not hasattr(native_lookup, "ticket")


def test_registration_status_recovers_a_grant_only_on_the_enrolled_device(hub):
    from concurrent.futures import ThreadPoolExecutor

    issuer, enrolled, other = (Client(hub) for _ in range(3))
    issuer.login("Issuer")
    grant = issuer.call("/v1/grant/create")
    redeem, status = "/v1/auth/redeem", "/v1/auth/registration/get"
    assert enrolled.call(status, token=grant.token).pending
    assert len(issuer.call("/v1/device/list").members) == 1

    def enroll():
        packet = enrolled.packet(redeem, token=grant.token, name="Enrolled", kind="desktop")
        return hub.post(redeem, json=packet)

    with ThreadPoolExecutor(max_workers=2) as pool:
        first, second = pool.submit(enroll), pool.submit(enroll)
        responses = [first.result(), second.result()]
    assert sorted(response.status_code for response in responses) == [200, 401]
    original = next(response.json()["data"] for response in responses if response.status_code == 200)
    recovered = enrolled.call(status, token=grant.token)
    assert recovered.registration == original["registration"]
    assert len(recovered.members) == 2
    other.call(status, 401, token=grant.token)

    enrolled.login("Enrolled again")
    assert enrolled.registration != recovered.registration
    enrolled.call(status, 401, token=grant.token)


def test_registration_conflicts_preserve_the_existing_account_and_authorization(hub, monkeypatch):
    joined, issuer = Client(hub), Client(hub)
    existing = joined.login("Joined")
    issuer.login("Issuer", username="other")
    token = issuer.call("/v1/grant/create").token
    redeem = "/v1/auth/redeem"
    payload = {"token": token, "name": "Joining", "kind": "desktop"}
    assert joined.call(redeem, 409, **payload).reason == "deviceBound"
    assert joined.call("/v1/device/list").registration == existing.registration

    joined.call("/v1/device/remove", target=joined.id)
    monkeypatch.setattr("service.accounts.MAX_DEVICES", 1)
    assert joined.call(redeem, 409, **payload).reason == "deviceLimit"
    monkeypatch.setattr("service.accounts.MAX_DEVICES", 2)
    assert joined.call(redeem, **payload).account == "other"


def test_retried_self_removal_cannot_remove_a_later_registration(hub):
    device = Client(hub)
    original = device.login("Device")
    remove = "/v1/device/remove"
    delayed_retry = device.packet(remove, target=device.id)
    device.call(remove, target=device.id)

    current = device.login("Device")
    assert current.registration != original.registration
    assert hub.post(remove, json=delayed_retry).status_code == 403
    assert device.call("/v1/device/list").registration == current.registration


def test_watch_is_signed_isolated_and_wakes_on_join_resume_and_removal(hub, monkeypatch):
    from concurrent.futures import ThreadPoolExecutor
    from time import sleep

    from service import presence

    a, b, c = (Client(hub) for _ in range(3))
    a.login("A")
    path = "/v1/device/watch"
    current = a.call("/v1/device/list").presence
    with ThreadPoolExecutor(max_workers=1) as pool:
        pending = pool.submit(a.call, path, cursor=current)
        c.login("C", username="other")
        sleep(0.25)
        assert not pending.done()
        b.login("B")
        assert pending.result(timeout=2).changed
    current = a.call("/v1/device/list").presence
    packet = b.packet(path, cursor=current, announce=True)
    assert hub.post(path, json=packet).json()["data"] == {"changed": True}
    assert hub.post(path, json=packet).status_code == 409
    assert a.call(path, cursor=current).changed
    current = a.call("/v1/device/list").presence
    monkeypatch.setattr(presence, "_WAIT_SECONDS", 0)
    assert not a.call(path, cursor=current).changed
    a.call("/v1/device/remove", target=b.id)
    assert a.call(path, cursor=current).changed
    b.call(path, 403, cursor=current)


def test_redis_watches_coalesce_without_sharing_cursors(monkeypatch):
    import asyncio
    from unittest.mock import Mock

    from fakeredis import FakeRedis

    from service import presence

    cache = FakeRedis()
    cache.mget = Mock(wraps=cache.mget)
    monkeypatch.setattr(presence.shared, "connection", lambda: cache)
    monkeypatch.setattr(presence, "_POLL_SECONDS", 0.01)
    cache.set("ruxhop:presence:left", "a" * 32)
    cache.set("ruxhop:presence:right", "b" * 32)

    async def read():
        return await asyncio.gather(
            *(presence._shared_cursor(account) for account in ["left", "right", "left"])
        )

    assert asyncio.run(read()) == ["a" * 32, "b" * 32, "a" * 32]
    assert cache.mget.call_count == 1
    assert not presence._pending


def test_isolation_reset_and_temporary(hub):
    a, b, c = [Client(hub) for _ in range(3)]
    a.login("A")
    b.login("B", "other")
    a.call("/v1/device/remove", 404, target=b.id)
    c.login("C", remember=False)
    c.call("/v1/grant/create", 401)
    c.call("/v1/device/remove", 404, target=a.id)
    grant = a.call("/v1/grant/create")
    provision("test", "different-long-password", reset=True)
    a.call("/v1/device/list", 403)
    c.call("/v1/auth/redeem", 401, token=grant.token, name="again", kind="web")
    assert len(b.call("/v1/device/list").members) == 1
    a.login("A", code=401)


def test_signatures_replay_and_errors(hub):
    a = Client(hub)
    a.login("A")
    path = "/v1/device/list"
    packet = a.packet(path)
    assert hub.post(path, json=packet).status_code == 200
    assert hub.post(path, json=packet).status_code == 409
    assert hub.post("/v1/grant/create", json=packet).status_code == 401
    assert (
        hub.post(path, json={**packet, "body": packet["body"] + " "}).status_code == 401
    )
    a.call(path, 408, time=now() - 300)
    assert hub.post(path, json={"password": "test-only"}).json()["code"] == 422
    assert hub.post(path, content=b"0" * 8200).status_code == 413
    assert hub.post("/v1/auth/register", json={}).status_code in (404, 405)


def test_expiry_and_revoked_issuer(hub, monkeypatch):
    a, b, c = [Client(hub) for _ in range(3)]
    a.login("A")
    b.login("B")
    first = a.call("/v1/grant/create").token
    b.call("/v1/device/remove", target=a.id)
    c.call("/v1/auth/redeem", 401, token=first, name="C", kind="web")
    second = b.call("/v1/grant/create").token
    later = now() + 150
    monkeypatch.setattr("service.accounts.now", lambda: later)
    c.call("/v1/auth/redeem", 401, time=later, token=second, name="C", kind="web")


def test_relay_modes_and_device_admission(hub, monkeypatch):
    a, b = Client(hub), Client(hub)
    url = "/internal/relay/authorize"

    def allowed(key):
        return hub.post(url, headers={"X-Iroh-Endpoint-Id": key}).content

    monkeypatch.setattr(settings, "bundled_relay", False)
    monkeypatch.setattr(settings, "relay_url", None)
    assert a.login("A").relay is None
    assert allowed(a.id) == b"false"
    external = Settings(relay_url="https://example.org:9443")
    monkeypatch.setattr(settings, "relay_url", external.relay_url)
    assert a.call("/v1/device/list").relay == "https://example.org:9443/"
    monkeypatch.setattr(settings, "bundled_relay", True)
    assert a.call("/v1/device/list").relay == "same-origin"
    assert allowed(a.id) == b"true"
    assert allowed("invalid") == allowed(b.id) == b"false"
    assert b.login("B", remember=False).relay == "same-origin"
    assert allowed(b.id) == b"true"
    a.call("/v1/device/remove", target=b.id)
    assert allowed(b.id) == b"false"
    b.login("B", remember=False)
    future = now() + 100000
    monkeypatch.setattr("service.relay.now", lambda: future)
    assert allowed(b.id) == b"false"


@pytest.mark.parametrize("value", [
    "http://example.org", "https://user:pw@example.org", "https://example.org/other",
    "https://example.org/?token=x", "https://example.org/#invalid",
])
def test_invalid_relay_setting(value):
    with pytest.raises(ValueError):
        Settings(relay_url=value)

def test_native_phone_login_and_share_membership(hub):
    desktop, phone, second = (Client(hub) for _ in range(3))
    desktop.login("Desk")
    phone.call("/v1/auth/login", username="test", password="example-test-password",
               kind="phone", name="iPhone")
    grant = desktop.call("/v1/grant/create")
    second.call("/v1/auth/redeem", token=grant.token, name="iPad", kind="phone")
    members = phone.call("/v1/device/list").members
    assert {m["id"] for m in members if m["kind"] == "phone"} == {phone.id, second.id}
    desktop.call("/v1/device/remove", target=phone.id)
    phone.call("/v1/device/list", 403)

from base64 import urlsafe_b64encode
from hashlib import sha256
from secrets import token_hex
from urllib.parse import parse_qs, urlsplit

import httpx
import pytest
from pydantic import HttpUrl, SecretStr
from test_directory import Client, hub  # noqa: F401

from config.settings import settings
from model.identity import ExternalIdentity
from repository.directory import initialize, transaction
from service import providers
from utils.security import digest

LINK = "/v1/oauth/link/confirm"
REDEEM = "/v1/auth/redeem"
GITHUB = "/v1/oauth/github/callback"


real_exchange = providers.exchange


@pytest.fixture
def center(hub, monkeypatch):  # noqa: F811
    hub.base_url = httpx.URL("https://testserver")
    monkeypatch.setattr(settings, "public_url", HttpUrl("https://testserver/"))
    for provider in ("github", "linuxdo"):
        monkeypatch.setattr(settings, f"{provider}_client_id", "sample")
        monkeypatch.setattr(settings, f"{provider}_client_secret", SecretStr(token_hex(32)))
    monkeypatch.setattr(providers, "exchange", lambda p, code, _: f"{p}:{code}")
    return hub


def begin(client, **kwargs):
    result = client.post("/v1/oauth/start", json={"provider": "github", **kwargs})
    assert result.status_code == 200
    return parse_qs(urlsplit(result.json()["data"]["url"]).query)["state"][0]


def authorize(client, code="96", provider="github", **kwargs):
    state = begin(client, provider=provider, **kwargs)
    route = GITHUB if provider == "github" else "/v1/oauth/callback"
    result = client.get(route, params={"state": state, "code": code}, follow_redirects=False)
    assert result.status_code == 303 and "error" not in result.headers["location"]
    response = client.post("/v1/oauth/finish", json={})
    assert response.status_code == 200
    return response.json()["data"]


def test_github_exchange_pkce_and_provider_isolation(center, monkeypatch):
    monkeypatch.setattr(providers, "exchange", real_exchange)
    monkeypatch.setattr(settings, "linuxdo_client_id", None)
    assert center.get("/v1/oauth/options").json()["data"]["github"]
    assert center.post("/v1/oauth/start", json={}).status_code == 404
    result = center.post("/v1/oauth/start", json={"provider": "github"})
    url = urlsplit(result.json()["data"]["url"])
    assert url.hostname == "github.com" and url.path == "/login/oauth/authorize"
    query = parse_qs(url.query)
    assert query["redirect_uri"] == ["https://testserver" + GITHUB]
    assert query["code_challenge_method"] == ["S256"]
    assert "scope" not in query

    def mock(request):
        if request.url.host == "github.com":
            assert request.url.path == "/login/oauth/access_token"
            body = parse_qs(request.content.decode())
            verifier = body["code_verifier"][0]
            s256 = urlsafe_b64encode(sha256(verifier.encode()).digest()).rstrip(b"=").decode()
            assert s256 == query["code_challenge"][0]
            assert body["redirect_uri"] == query["redirect_uri"]
            return httpx.Response(200, json={"access_token": "fake"})
        assert str(request.url) == "https://api.github.com/user"
        assert request.headers["authorization"] == "Bearer fake"
        return httpx.Response(200, json={"id": 96, "login": "test"})

    original = httpx.Client
    monkeypatch.setattr(
        providers.httpx, "Client", lambda **kw: original(transport=httpx.MockTransport(mock), **kw)
    )
    params = {"state": query["state"][0], "code": "test"}
    assert center.get("/v1/oauth/callback", params=params).status_code == 401
    assert center.get(GITHUB, params=params, follow_redirects=False).status_code == 303
    result = center.post("/v1/oauth/finish", json={}).json()["data"]
    account = Client(center).call(REDEEM, token=result["token"], name="A", kind="web")
    assert account.account != "test"
    assert account.providers == {"github": True}


def test_desktop_proof_required_and_single_use(center):
    secret = token_hex(32)
    result = authorize(center, challenge=digest(secret))
    assert set(result) == {"ticket", "challenge"}
    path = "/v1/oauth/desktop/collect"
    args = {"ticket": result["ticket"], "verifier": token_hex(32)}
    assert center.post(path, json=args).status_code == 401
    args["verifier"] = secret
    grant = center.post(path, json=args).json()["data"]
    assert grant["provider"] == "github"
    assert center.post(path, json=args).status_code == 401
    Client(center).call(REDEEM, token=grant["token"], name="A", kind="desktop")


def test_link_needs_device_and_confirmation_then_reuses_group(center):
    a, b = Client(center), Client(center)
    first = authorize(center, provider="linuxdo")
    group = a.call(REDEEM, token=first["token"], name="A", kind="desktop")
    assert group.providers == {"linuxdo": True, "github": False}
    b.login("B")
    result = authorize(center, link_device=a.id, web=True)
    assert "token" not in result
    params = {"provider": "github", "proof": result["proof"]}
    assert not a.call("/v1/device/list").providers["github"]
    b.call(LINK, 401, **params)
    a.call(LINK, 401, **{**params, "provider": "linuxdo"})
    assert a.call(LINK, **params).providers["github"]
    a.call(LINK, 401, **params)
    second = authorize(center)
    other = Client(center).call(REDEEM, token=second["token"], name="C", kind="web")
    assert other.account == group.account and len(other.members) == 2


def test_duplicate_provider_cannot_merge_or_replace_accounts(center):
    a, b = Client(center), Client(center)
    a.login("A")
    b.login("B", "other")
    for device, code, status in ((a, "321", 0), (b, "321", 409), (a, "322", 409)):
        proof = authorize(center, code, web=True, link_device=device.id)["proof"]
        device.call(LINK, status, proof=proof, provider="github")
    assert a.call("/v1/device/list").providers["github"]
    assert not b.call("/v1/device/list").providers["github"]


def test_temporary_and_revoked_devices_cannot_link(center):
    a, b = Client(center), Client(center)
    a.login("A")
    assert b.login("B", remember=False).providers == {}
    proof = authorize(center, web=True, link_device=b.id)["proof"]
    b.call(LINK, 401, proof=proof, provider="github")
    a.call("/v1/device/remove", target=b.id)
    b.call(LINK, 403, proof=proof, provider="github")


def test_binding_proof_expires_when_device_signs_in_again(center):
    a = Client(center)
    a.login("A")
    state = begin(center, link_device=a.id, web=True)
    a.login("A")
    result = center.get(GITHUB, params={"state": state, "code": "96"}, follow_redirects=False)
    assert result.status_code == 303
    proof = center.post("/v1/oauth/finish", json={}).json()["data"]["proof"]
    a.call(LINK, 401, provider="github", proof=proof)
    assert not a.call("/v1/device/list").providers["github"]


def test_legacy_upgrade_idempotent(center):
    with transaction() as store:
        store.save(ExternalIdentity(subject="linuxdo:96", username="test"))
    initialize()
    initialize()
    grant = authorize(center, provider="linuxdo")
    a = Client(center)
    assert a.call(REDEEM, name="A", token=grant["token"], kind="desktop").account == "test"
    secret = token_hex(32)
    result = authorize(center, link_device=a.id, challenge=digest(secret))
    data = center.post(
        "/v1/oauth/desktop/collect", json={"ticket": result["ticket"], "verifier": secret}
    ).json()["data"]
    a.call(LINK, provider="github", proof=data["proof"])
    initialize()
    assert all(a.call("/v1/device/list").providers.values())


def test_cancelled_state_is_consumed_and_invalid_targets_rejected(center):
    state = begin(center, web=True)
    response = center.get(
        GITHUB, params={"state": state, "error": "access_denied"}, follow_redirects=False
    )
    assert response.headers["location"] == "/?login=web&error=cancelled"
    assert center.get(GITHUB, params={"state": state, "code": "96"}).status_code == 401
    for opt in (
        {"provider": "unknown"},
        {"challenge": token_hex(32), "web": True},
        {"link_device": token_hex(32)},
    ):
        assert center.post("/v1/oauth/start", json=opt).status_code == 422

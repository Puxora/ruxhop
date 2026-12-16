from secrets import token_hex
from urllib.parse import parse_qs, urlparse

import httpx
import pytest
from pydantic import HttpUrl, SecretStr
from test_directory import Client, hub  # noqa: F401

from config.settings import settings
from service import identity, providers


@pytest.fixture
def oauth(hub, monkeypatch):  # noqa: F811
    monkeypatch.setattr(settings, "public_url", HttpUrl("https://testserver/"))
    monkeypatch.setattr(settings, "linuxdo_client_id", "test-id")
    monkeypatch.setattr(settings, "linuxdo_client_secret", SecretStr(token_hex(32)))
    hub.base_url = httpx.URL("https://testserver")
    return hub


def start(client, web=False):
    response = client.post("/v1/oauth/start", json={"web": web})
    assert (
        "HttpOnly" in response.headers["set-cookie"] and "Secure" in response.headers["set-cookie"]
    )
    url = urlparse(response.json()["data"]["url"])
    assert url.hostname == "connect.linux.do"
    query = parse_qs(url.query)
    assert query["redirect_uri"] == ["https://testserver/v1/oauth/callback"]
    return {"state": query["state"][0], "code": "mock-code"}


def finish(client, web=False):
    params = start(client, web)
    redirect = client.get("/v1/oauth/callback", params=params, follow_redirects=False)
    assert redirect.status_code == 303
    assert redirect.headers["location"] == ("/?login=web" if web else "/?login=complete")
    result = client.post("/v1/oauth/finish", json={}).json()
    assert result["code"] == 0
    assert client.post("/v1/oauth/finish", json={}).status_code == 401
    return result["data"]["token"]


def test_bound_one_time_login(oauth, monkeypatch):
    params = start(oauth)
    oauth.cookies.clear()
    assert oauth.get("/v1/oauth/callback", params=params).status_code == 401
    monkeypatch.setattr(providers, "exchange", lambda *_: "linuxdo:123")
    a, b, c = [Client(oauth) for _ in range(3)]
    first = finish(oauth)
    account = a.call("/v1/auth/redeem", token=first, name="A", kind="desktop").account
    b.call("/v1/auth/redeem", 401, token=first, name="B", kind="web")
    assert (
        b.call("/v1/auth/redeem", token=finish(oauth, True), name="B", kind="web").account
        == account
    )
    monkeypatch.setattr(providers, "exchange", lambda *_: "linuxdo:456")
    other = c.call("/v1/auth/redeem", token=finish(oauth), name="C", kind="phone")
    assert other.account != account and len(other.members) == 1


def test_provider_exchange(oauth, monkeypatch):
    requests = []

    def handler(request):
        requests.append(request)
        if request.url.path == "/oauth2/token":
            assert request.headers["authorization"].startswith("Basic ")
            return httpx.Response(200, json={"access_token": "test-access"})
        assert request.url.path == "/api/user"
        assert request.headers["authorization"] == "Bearer test-access"
        return httpx.Response(
            200, json={"id": 42, "active": True, "username": "test", "name": "Display Name"}
        )

    original = httpx.Client
    monkeypatch.setattr(
        providers.httpx,
        "Client",
        lambda **kw: original(transport=httpx.MockTransport(handler), **kw),
    )
    result = Client(oauth).call("/v1/auth/redeem", token=finish(oauth), name="phone", kind="phone")
    assert result.account != "test" and len(requests) == 2
    assert result.login_provider == "linuxdo"
    assert result.identities == {"linuxdo": "test"}


def test_expired_request(oauth, monkeypatch):
    params = start(oauth)
    later = identity.now() + 301
    monkeypatch.setattr(identity, "now", lambda: later)
    assert oauth.get("/v1/oauth/callback", params=params).status_code == 401

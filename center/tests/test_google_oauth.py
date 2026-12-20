from base64 import urlsafe_b64encode
from hashlib import sha256
from urllib.parse import parse_qs, urlsplit

import httpx
import pytest
from pydantic import HttpUrl, SecretStr, ValidationError
from test_directory import Client
from test_directory import hub as directory_hub  # noqa: F401

from config.settings import Settings, settings
from service import providers
from utils.security import digest

CALLBACK = "/v1/oauth/google/callback"
PUBLIC_URL = "https://testserver:8443"
START = "/v1/oauth/start"
FINISH = "/v1/oauth/finish"
REDEEM = "/v1/auth/redeem"


@pytest.fixture
def google(directory_hub, monkeypatch):  # noqa: F811
    # Module names are inert test markers. All provider traffic stays in memory.
    directory_hub.base_url = httpx.URL(PUBLIC_URL)
    monkeypatch.setattr(settings, "public_url", HttpUrl(PUBLIC_URL))
    monkeypatch.setattr(settings, "google_client_id", __name__)
    monkeypatch.setattr(settings, "google_client_secret", SecretStr(__name__))
    profile = {"sub": "00123", "name": "  Test\n User  "}
    calls = []

    def respond(request):
        if str(request.url) == "https://oauth2.googleapis.com/token":
            assert request.method == "POST"
            body = parse_qs(request.content.decode())
            assert body["grant_type"] == ["authorization_code"]
            assert body["redirect_uri"] == [PUBLIC_URL + CALLBACK]
            assert body["client_secret"] == [__name__]
            calls.append(body["code_verifier"][0])
            return httpx.Response(200, json={"access_token": __name__})
        assert str(request.url) == "https://openidconnect.googleapis.com/v1/userinfo"
        assert request.method == "GET"
        assert request.headers["Authorization"] == f"Bearer {__name__}"
        return httpx.Response(200, json=profile)

    client = httpx.Client
    monkeypatch.setattr(
        providers.httpx, "Client", lambda **kw: client(transport=httpx.MockTransport(respond), **kw)
    )
    return directory_hub, profile, calls


def begin(hub, **options):
    result = hub.post(START, json={"provider": "google", **options})
    assert result.status_code == 200
    url = urlsplit(result.json()["data"]["url"])
    assert url.scheme == "https" and url.netloc == "accounts.google.com"
    assert url.path == "/o/oauth2/v2/auth"
    query = parse_qs(url.query)
    assert query["response_type"] == ["code"]
    assert query["redirect_uri"] == [PUBLIC_URL + CALLBACK]
    assert query["scope"] == ["openid profile"]
    assert query["code_challenge_method"] == ["S256"]
    assert "client_secret" not in query and "code_verifier" not in query
    return query


def authorize(hub, **options):
    state = begin(hub, **options)["state"][0]
    result = hub.get(CALLBACK, params={"state": state, "code": __name__}, follow_redirects=False)
    assert result.status_code == 303 and "error" not in result.headers["location"]
    return hub.post(FINISH, json={}).json()["data"]


def test_web_login_uses_google_subject_and_bound_code(google):
    hub, profile, calls = google
    assert hub.get("/v1/oauth/options").json()["data"]["google"] is True
    query = begin(hub, web=True)
    params = {"state": query["state"][0], "code": __name__}
    assert hub.get("/v1/oauth/github/callback", params=params).status_code == 401
    assert not calls
    response = hub.get(CALLBACK, params=params, follow_redirects=False)
    assert response.headers["location"] == "/?login=web"
    challenge = urlsafe_b64encode(sha256(calls[0].encode()).digest()).rstrip(b"=").decode()
    assert query["code_challenge"] == [challenge]
    grant = hub.post(FINISH, json={}).json()["data"]
    assert grant["provider"] == "google"
    assert hub.post(FINISH, json={}).status_code == 401
    assert hub.get(CALLBACK, params=params).status_code == 401
    first = Client(hub).call(REDEEM, token=grant["token"], name="A", kind="web")
    assert first.login_provider == "google"
    assert first.identities == {"google": "Test User"}
    profile["name"] = "Renamed"
    again = authorize(hub, web=True)
    second = Client(hub).call(REDEEM, token=again["token"], name="B", kind="web")
    assert second.account == first.account
    assert second.identities == {"google": "Renamed"}
    profile["sub"] = "123"
    other = authorize(hub, web=True)
    third = Client(hub).call(REDEEM, token=other["token"], name="C", kind="web")
    assert third.account != first.account


def test_link_then_native_login_uses_existing_group(google):
    hub, _, _ = google
    member = Client(hub)
    group = member.login("A")
    link = authorize(hub, web=True, link_device=member.id)
    assert link["identity"] == "google:00123"
    member.call("/v1/oauth/link/confirm", provider="google", proof=link["proof"])
    assert member.call("/v1/device/list").providers["google"] is True
    verifier = digest(__name__)
    ticket = authorize(hub, challenge=digest(verifier))
    assert set(ticket) == {"ticket", "challenge"}
    reply = hub.post(
        "/v1/oauth/desktop/collect", json={"ticket": ticket["ticket"], "verifier": verifier}
    )
    assert reply.status_code == 200
    grant = reply.json()["data"]
    device = Client(hub).call(REDEEM, token=grant["token"], name="B", kind="desktop")
    assert device.account == group.account and device.login_provider == "google"


@pytest.mark.parametrize("subject", [None, "", " ", 123, "bad\nname", "x" * 256])
def test_malformed_google_identity_is_rejected(google, subject):
    hub, profile, _ = google
    profile["sub"] = subject
    state = begin(hub, web=True)["state"][0]
    response = hub.get(CALLBACK, params={"state": state, "code": __name__}, follow_redirects=False)
    assert response.headers["location"] == "/?login=web&error=failed"
    assert hub.post(FINISH, json={}).status_code == 401


def test_cancelled_google_state_cannot_be_replayed(google):
    hub, _, calls = google
    state = begin(hub, web=True)["state"][0]
    response = hub.get(CALLBACK, params={"state": state}, follow_redirects=False)
    assert response.headers["location"] == "/?login=web&error=cancelled"
    assert hub.get(CALLBACK, params={"state": state, "code": __name__}).status_code == 401
    assert not calls


def test_google_disabled_until_configured(directory_hub):  # noqa: F811
    assert directory_hub.get("/v1/oauth/options").json()["data"]["google"] is False
    assert directory_hub.post(START, json={"provider": "google"}).status_code == 404
    for partial in (
        {"google_client_id": __name__, "public_url": PUBLIC_URL},
        {"google_client_secret": __name__, "public_url": PUBLIC_URL},
        {"google_client_id": __name__, "google_client_secret": __name__},
    ):
        with pytest.raises(ValidationError, match="Google"):
            Settings(_env_file=None, **partial)


def test_long_subject_fits_existing_storage_and_cannot_alias_a_literal():
    subject, _ = providers.google_identity({"sub": "x" * 255})
    literal, _ = providers.google_identity({"sub": subject.removeprefix("google:")})
    assert len(subject) <= 96 and subject != literal

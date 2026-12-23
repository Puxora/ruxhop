from secrets import token_hex

import fakeredis
import pytest
from pydantic import HttpUrl, SecretStr, ValidationError
from test_directory import Client, hub  # noqa: F401

from config.settings import Settings, settings
from core import shared
from utils.security import now

BASE = "/v1/pool/"
OFFICIAL = "https://official.example/"
PREFERENCE = BASE + "preference/update"
LIST = "/v1/device/list"


@pytest.fixture
def pool(hub, monkeypatch):  # noqa: F811
    token = token_hex(32)
    monkeypatch.setattr(settings, "pool_admin_token", SecretStr(token))
    monkeypatch.setattr(settings, "relay_url", HttpUrl(OFFICIAL))
    monkeypatch.setattr(settings, "pool_enabled", True)
    return Pool(hub, token)


class Pool:
    def __init__(self, client, admin):
        self.hub, self.admin = client, admin

    def post(self, path, auth=None, status=200, **data):
        headers = {"Authorization": "Bearer " + auth} if auth else {}
        result = self.hub.post(BASE + path, json=data, headers=headers)
        assert result.status_code == status, result.text
        return result.json()["data"]

    def add(self, name, region="", capacity=12):
        url = f"https://{name}.example/"
        item = self.post("invite/create", self.admin, url=url, region=region)
        token = token_hex(32)
        self.post("node/enroll", invitation=item["invitation"], credential=token, url=url)
        self.beat(token, capacity=capacity)
        return item["id"], token

    def beat(self, token, **kwargs):
        data = {
            "connections": 0,
            "capacity": 12,
            "mbps": 20,
            "quota_bytes": 100,
            "used_bytes": 0,
            "accepting": True,
            **kwargs,
        }
        return self.post("node/heartbeat", token, **data)

    def change(self, key, action):
        return self.post("node/update", self.admin, id=key, action=action)

    def allow(self, token, device, status=200):
        return self.post("node/authorize", token, status, endpoint=device.id)


def test_admin_enrollment_and_replay(pool):
    pool.post("overview/get", status=401)
    pool.post("invite/create", "bad", 403, url=OFFICIAL)
    for url in ("http://127.0.0.1", "https://example.org/path", "https://a:b@host"):
        pool.post("invite/create", pool.admin, 422, url=url)
    invitation = pool.post("invite/create", pool.admin, url=OFFICIAL)["invitation"]
    node = {"invitation": invitation, "credential": token_hex(32)}
    pool.post("node/enroll", status=403, url="https://other.example/", **node)
    pool.post("node/enroll", url=OFFICIAL, **node)
    pool.post(
        "node/enroll", status=403, url=OFFICIAL, invitation=invitation, credential=token_hex(32)
    )
    overview = pool.post("overview/get", pool.admin)
    assert node["credential"] not in str(overview) and invitation not in str(overview)
    assert not overview["nodes"][0]["healthy"]


def test_consent_and_authorization(pool):
    _, official = pool.add("official")
    _, community = pool.add("shared")
    a, b, c = [Client(pool.hub) for _ in range(3)]
    assert a.login("A").relay == OFFICIAL
    b.login("B", remember=False)
    c.login("C", username="other")
    b.call(PREFERENCE, 401, community=True)
    pool.allow(community, a, 403)
    pool.allow(official, a)
    assert a.call(PREFERENCE, community=True).relay == "https://shared.example/"
    assert b.call(LIST).relay == "https://shared.example/"
    assert c.call(LIST).relay == OFFICIAL
    ticket = pool.allow(community, a)
    assert set(ticket) == {"account", "mbps"} and ticket == pool.allow(community, b)
    assert ticket["mbps"] == 4 and ticket["account"] != "test"
    pool.allow(official, a, 403)
    pool.allow(community, c, 403)
    a.call("/v1/device/remove", target=b.id)
    pool.allow(community, b, 403)
    assert a.call(PREFERENCE, community=False).relay == OFFICIAL
    pool.allow(community, a, 403)


def test_distribution_drain_expiry_and_revocation(pool, monkeypatch):
    first, token = pool.add("first", "sg")
    _, next_token = pool.add("second", "us")
    a, b = [Client(pool.hub) for _ in range(2)]
    a.login("A")
    b.login("B", username="other")
    assert a.call(PREFERENCE, community=True, region="sg").relay == "https://first.example/"
    pool.change(first, "drain")
    assert b.call(PREFERENCE, community=True, region="sg").relay == "https://second.example/"
    assert a.call(LIST).relay == "https://first.example/"
    pool.change(first, "pause")
    pool.allow(token, a, 403)
    assert a.call(LIST).relay == "https://second.example/"
    pool.beat(next_token, used_bytes=100)
    assert a.call(LIST).relay == OFFICIAL
    pool.change(first, "resume")
    assert a.call(LIST).relay == "https://first.example/"
    pool.change(first, "revoke")
    pool.allow(token, a, 403)
    assert a.call(LIST).relay == OFFICIAL
    pool.beat(next_token)
    assert a.call(LIST).relay == "https://second.example/"
    later = now() + 46
    monkeypatch.setattr("service.accounts.now", lambda: later)
    assert a.call(LIST, time=later).relay == OFFICIAL


def test_capacity_and_disabled_mode(pool, monkeypatch):
    pool.add("small", capacity=2)
    a, b = Client(pool.hub), Client(pool.hub)
    a.login("A")
    b.login("B", username="other")
    assert a.call(PREFERENCE, community=True).pool["source"] == "community"
    assert b.call(PREFERENCE, community=True).pool["source"] == "official"
    monkeypatch.setattr(settings, "pool_enabled", False)
    pool.post("overview/get", pool.admin, 404)
    assert not hasattr(a.call(LIST), "pool")
    with pytest.raises(ValidationError):
        Settings(_env_file=None, pool_enabled=True, relay_url=None)


def test_account_rate_and_busy_route(pool):
    _, token = pool.add("official")
    a, b = Client(pool.hub), Client(pool.hub)
    a.login("A")
    b.login("B")
    a.call(PREFERENCE, community=True)
    a.call(LIST, transferring=True)
    pool.add("shared")
    assert b.call(LIST).relay == OFFICIAL
    b.call(PREFERENCE, 409, community=False)
    pool.post("account/update", "invalid", 403, username="test", mbps=8)
    pool.post("account/update", pool.admin, 422, username="test", mbps=0)
    pool.post("account/update", pool.admin, username="test", mbps=8)
    rows = pool.post("account/list", pool.admin)["items"]
    assert rows[-1]["username"] == "test"
    assert rows[-1]["devices"] == 2
    assert rows[-1]["mbps"] == 8
    assert rows[-1]["community"] is True
    assert rows[-1]["blocked"] is False
    assert rows[-1]["providers"] == []
    assert rows[-1]["last_active"] > 0
    assert pool.allow(token, a)["mbps"] == pool.allow(token, b)["mbps"] == 8
    pool.post("account/update", pool.admin, username="test", mbps=None)
    assert pool.allow(token, a)["mbps"] == settings.account_mbps


def test_shared_replay_and_login_limit(pool, monkeypatch):
    server = fakeredis.FakeServer()
    fake = fakeredis.FakeRedis(server=server)
    monkeypatch.setattr(settings, "redis_url", SecretStr("redis://localhost"))
    monkeypatch.setattr(shared, "connection", lambda: fake)
    a = Client(pool.hub)
    a.login("A")
    packet = a.packet(LIST)
    assert pool.hub.post(LIST, json=packet).status_code == 200
    assert pool.hub.post(LIST, json=packet).status_code == 409
    assert sum(shared.login_allowed("client", 900) for _ in range(20)) == 12
    assert shared.login_allowed("client", 960)
    server.connected = False
    a.call(LIST, 503)


def test_account_blocking_search_and_filters(pool):
    _, official = pool.add("official")
    a = Client(pool.hub)
    b = Client(pool.hub)
    a.login("A")
    b.login("B", username="other")
    pool.allow(official, a)
    pool.allow(official, b)

    res = pool.post("account/update", pool.admin, username="test", blocked=True)
    assert res["blocked"] is True
    pool.allow(official, a, 403)
    assert a.call(LIST).relay is None
    pool.allow(official, b)

    blocked_rows = pool.post("account/list", pool.admin, filter="blocked")["items"]
    assert [row["username"] for row in blocked_rows] == ["test"]

    search_rows = pool.post("account/list", pool.admin, query="oth")["items"]
    assert [row["username"] for row in search_rows] == ["other"]

    pool.post("account/update", pool.admin, username="other", mbps=16)
    custom_rows = pool.post("account/list", pool.admin, filter="custom_rate")["items"]
    assert [row["username"] for row in custom_rows] == ["other"]

    pool.post("account/update", pool.admin, username="test", blocked=False)
    assert a.call(LIST).relay == OFFICIAL
    assert pool.allow(official, a)["mbps"] == settings.account_mbps


def test_node_meta_and_public_status_sanitization(pool):
    official_id, official_token = pool.add("official", "us-west")
    shared_id, shared_token = pool.add("secret-community-host", "jp-tokyo")
    pool.post(
        "node/meta/update",
        pool.admin,
        id=official_id,
        region="us-west",
        label="Official US-West",
        contributor="RuxHop",
        contributor_url="https://github.com/Puxora/ruxhop",
    )
    pool.post(
        "node/meta/update",
        pool.admin,
        id=shared_id,
        region="jp-tokyo",
        label="Tokyo #1",
        contributor="@alice",
        contributor_url="https://github.com/alice",
    )
    pool.post(
        "node/meta/update",
        pool.admin,
        status=422,
        id=shared_id,
        region="jp-tokyo",
        label="Bad",
        contributor="x",
        contributor_url="javascript:alert(1)",
    )
    pool.beat(official_token, connections=4, capacity=20, mbps=100, used_bytes=50, quota_bytes=500)
    pool.beat(shared_token, connections=6, capacity=12, mbps=50, used_bytes=80, quota_bytes=1000)

    # Create a pending node that should never appear on public status
    pool.post("invite/create", pool.admin, url="https://pending-secret.example/", region="sg")

    res = pool.hub.get(BASE + "public/get")
    assert res.status_code == 200
    assert res.headers.get("access-control-allow-origin") == "*"
    body = res.json()["data"]
    serialized = str(body)
    assert "secret-community-host" not in serialized
    assert "pending-secret" not in serialized
    assert "official.example" not in serialized
    assert body["summary"]["status"] == "operational"
    assert body["summary"]["healthy_nodes"] == 2
    assert body["summary"]["community_nodes"] == 1
    assert body["summary"]["regions"] == ["jp-tokyo", "us-west"]
    assert len(body["nodes"]) == 2
    community_item = next(item for item in body["nodes"] if not item["official"])
    assert community_item["label"] == "Tokyo #1"
    assert community_item["contributor"] == "@alice"
    assert community_item["contributor_url"] == "https://github.com/alice"
    assert community_item["load"] == "medium"
    assert community_item["load_percent"] == 50

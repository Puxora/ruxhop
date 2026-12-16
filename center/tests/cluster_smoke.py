"""Run against the disposable PostgreSQL and Redis services in the CI job."""

from concurrent.futures import ThreadPoolExecutor
from secrets import token_hex

from fastapi.testclient import TestClient
from pydantic import HttpUrl, SecretStr
from test_directory import Client
from test_pool import LIST, OFFICIAL, PREFERENCE, Pool

from config.settings import settings
from core import shared
from main import app
from repository.directory import engine
from service.accounts import provision


def test_parallel_assignment(monkeypatch):
    assert engine.url.host == "127.0.0.1" and engine.url.database == "ruxhop_ci"
    assert settings.redis_url and settings.redis_url.get_secret_value().startswith("redis://127.0.0.1:")
    admin = token_hex(32)
    monkeypatch.setattr(settings, "pool_enabled", True)
    monkeypatch.setattr(settings, "relay_url", HttpUrl(OFFICIAL))
    monkeypatch.setattr(settings, "pool_admin_token", SecretStr(admin))
    with TestClient(app) as hub:
        pool = Pool(hub, admin)
        pool.add("community", capacity=2)
        devices = [Client(hub), Client(hub)]
        for device in devices:
            name = token_hex(10)
            provision(name, "example-test-password")
            device.login("test", username=name)
        packet = devices[0].packet(LIST)
        assert hub.post(LIST, json=packet).status_code == 200
        shared.connection.cache_clear()
        assert hub.post(LIST, json=packet).status_code == 409
        with ThreadPoolExecutor(max_workers=2) as workers:
            relays = list(workers.map(lambda d: d.call(PREFERENCE, community=True).relay, devices))
        assert sorted(relays) == ["https://community.example/", OFFICIAL]
        assert [d.call(LIST).relay for d in devices] == relays
        assert len(pool.post("account/list", admin)["items"]) == 2

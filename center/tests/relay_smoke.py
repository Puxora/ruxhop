"""Opt-in end-to-end test. Run with uv run python -m pytest tests/relay_smoke.py."""

import json
import socket
import subprocess
from secrets import token_hex
from threading import Thread
from time import monotonic, sleep

import uvicorn
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from test_directory import Client, hub  # noqa: F401
from test_pool import OFFICIAL, pool  # noqa: F401

from main import app


def test_center_and_relay(pool, monkeypatch, tmp_path):  # noqa: F811
    command = ["cargo", "test", "--locked", "-p", "ruxhop-relay"]
    subprocess.run([*command, "--no-run"], check=True)
    grant = pool.post("invite/create", pool.admin, url=OFFICIAL)
    for seed in (1, 2, 3):
        device = Client(pool.hub)
        device.key = Ed25519PrivateKey.from_private_bytes(bytes([seed]) * 32)
        device.id = device.key.public_key().public_bytes_raw().hex()
        assert device.login(f"peer-{seed}", "other" if seed == 3 else "test").relay == OFFICIAL

    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        config = uvicorn.Config(app, lifespan="off", log_level="error", access_log=False)
        server = uvicorn.Server(config)
        thread = Thread(target=server.run, kwargs={"sockets": [sock]}, daemon=True)
        thread.start()
        try:
            deadline = monotonic() + 10
            while not server.started and monotonic() < deadline:
                sleep(0.05)
            assert server.started
            options = {
                **grant,
                "center": f"http://127.0.0.1:{sock.getsockname()[1]}/",
                "admin": pool.admin,
                "token": token_hex(32),
                "relay": OFFICIAL,
                "ledger": str(tmp_path / "test.json"),
            }
            monkeypatch.setenv("RUXHOP_TEST_CONFIG", json.dumps(options))
            subprocess.run(
                [*command, "tests::authenticated_accounts_are_isolated", "--", "--exact"],
                timeout=60,
                check=True,
            )
            stats = pool.post("overview/get", pool.admin)
            node = stats["nodes"][0]
            assert node["state"] == "revoked" and node["connections"] == 0
            assert node["used_bytes"] > 0
        finally:
            server.should_exit = True
            thread.join(timeout=5)

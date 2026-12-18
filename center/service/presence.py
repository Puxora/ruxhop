"""Account-scoped invalidations. No open database transaction during a watch."""

import asyncio
from collections import OrderedDict
from secrets import token_hex
from threading import Lock
from time import monotonic

from loguru import logger
from redis import RedisError
from starlette.concurrency import run_in_threadpool

from config.settings import settings
from core import shared

_EMPTY = "0" * 32
_local: OrderedDict[str, str] = OrderedDict()
_lock = Lock()
_WAIT_SECONDS = 7
_POLL_SECONDS = 0.2
_pending: dict[asyncio.AbstractEventLoop, tuple[set[str], asyncio.Task]] = {}


def _key(account: str) -> str:
    return f"ruxhop:presence:{account}"


def _decode(value: bytes | str | None) -> str:
    return value.decode() if isinstance(value, bytes) else value or _EMPTY


def cursor(account: str) -> str:
    if settings.redis_url:
        try:
            return _decode(shared.connection().get(_key(account)))
        except RedisError:
            logger.opt(exception=True).warning("设备变更通知读取失败")
    with _lock:
        return _local.get(account, _EMPTY)


def publish(account: str):
    token = token_hex(16)
    with _lock:
        _local[account] = token
        _local.move_to_end(account)
        if len(_local) > 8192:
            _local.popitem(last=False)
    if settings.redis_url:
        try:
            shared.connection().set(_key(account), token, ex=86400)
        except RedisError:
            # The directory mutation already committed. Never ask a client to replay it.
            logger.opt(exception=True).warning("设备变更通知发布失败")


def _read_cursors(accounts: list[str]) -> dict[str, str]:
    try:
        values = shared.connection().mget([_key(name) for name in accounts])
        return {name: _decode(value) for name, value in zip(accounts, values, strict=True)}
    except RedisError:
        logger.opt(exception=True).warning("设备变更通知批量读取失败")
        with _lock:
            return {name: _local.get(name, _EMPTY) for name in accounts}


async def _flush(loop: asyncio.AbstractEventLoop):
    try:
        await asyncio.sleep(_POLL_SECONDS)
    finally:
        with _lock:
            accounts, _ = _pending.pop(loop)
    return await run_in_threadpool(_read_cursors, list(accounts))


async def _shared_cursor(account: str) -> str:
    # Coalesce all watches on a worker into a single Redis read per tick, without
    # dedicating a database connection or thread to each waiting device.
    loop = asyncio.get_running_loop()
    with _lock:
        if loop not in _pending:
            _pending[loop] = set(), asyncio.create_task(_flush(loop))
        accounts, task = _pending[loop]
        accounts.add(account)
    return (await asyncio.shield(task))[account]


async def wait_for_change(packet, disconnected):
    from service.accounts import dispatch

    account, expected = await run_in_threadpool(dispatch, packet, "/v1/device/watch")
    deadline = monotonic() + _WAIT_SECONDS
    while not await disconnected():
        current = await _shared_cursor(account) if settings.redis_url else cursor(account)
        if current != expected:
            return {"changed": True}
        if monotonic() >= deadline:
            break
        if not settings.redis_url:
            await asyncio.sleep(_POLL_SECONDS)
    return {"changed": False}

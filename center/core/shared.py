"""Optional cross-worker replay protection and login throttling."""

from functools import lru_cache

from redis import Redis, RedisError

from config.settings import settings
from core.errors import Problem


@lru_cache(maxsize=1)
def connection():
    return Redis.from_url(
        settings.redis_url.get_secret_value(),
        socket_timeout=2,
        socket_connect_timeout=2,
        retry_on_timeout=False,
    )


def claim_nonce(nonce: str, ttl: int) -> bool:
    try:
        return bool(connection().set(f"ruxhop:nonce:{nonce}", 1, ex=ttl, nx=True))
    except RedisError:
        raise Problem(503, "请求校验服务暂时不可用") from None


def login_allowed(client: str, at: int) -> bool:
    key = f"ruxhop:login:{client}:{at // 60}"
    try:
        count, _ = connection().pipeline().incr(key).expire(key, 120).execute()
        return count <= 12
    except RedisError:
        raise Problem(503, "登录服务暂时不可用") from None

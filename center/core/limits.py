from collections import deque
from time import monotonic

from starlette.concurrency import run_in_threadpool

from config.settings import settings
from constants.limits import MAX_REQUEST_BYTES
from core import shared
from core.errors import Problem, response
from utils.security import now


class RequestLimits:
    def __init__(self, app):
        self.app = app
        self.attempts = {}

    async def __call__(self, scope, receive, send):
        if (
            scope["type"] == "http"
            and scope["path"].startswith("/v1/")
            and scope["method"] == "POST"
        ):
            headers = dict(scope["headers"])
            length = headers.get(b"content-length", b"")
            if (
                not length.isdigit()
                or len(length) > 6
                or int(length) > MAX_REQUEST_BYTES
                or b"transfer-encoding" in headers
            ):
                return await response(413, "请求大小无效")(scope, receive, send)
            if scope["path"].rstrip("/") in (
                "/v1/auth/login",
                "/v1/auth/redeem",
                "/v1/auth/registration/get",
                "/v1/connection/request",
                "/v1/connection/guest/create",
                "/v1/pool/node/enroll",
                "/v1/oauth/start",
                "/v1/oauth/desktop/collect",
                "/v1/oauth/link/confirm",
            ):
                client = (scope.get("client") or ("local",))[0]
                if settings.redis_url:
                    try:
                        allowed = await run_in_threadpool(shared.login_allowed, client, now())
                    except Problem as exc:
                        return await response(exc.code, exc.message)(scope, receive, send)
                    if not allowed:
                        return await response(429, "登录过于频繁，请稍后再试")(scope, receive, send)
                    return await self.app(scope, receive, send)
                current = monotonic()
                if len(self.attempts) >= 4096:
                    self.attempts = {
                        k: q for k, q in self.attempts.items() if q and q[-1] > current - 60
                    }
                attempts = self.attempts.setdefault(client, deque())
                while attempts and attempts[0] <= current - 60:
                    attempts.popleft()
                if len(attempts) >= 12 or len(self.attempts) > 4096:
                    return await response(429, "登录过于频繁，请稍后再试")(scope, receive, send)
                attempts.append(current)
        await self.app(scope, receive, send)

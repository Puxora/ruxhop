from collections import deque
from time import monotonic
from constants.limits import MAX_REQUEST_BYTES
from core.errors import response


class RequestLimits:
    def __init__(self, app):
        self.app = app
        self.attempts = {}

    async def __call__(self, scope, receive, send):
        if scope["type"] == "http" and scope["path"].startswith("/v1/"):
            headers = dict(scope["headers"])
            length = headers.get(b"content-length", b"")
            if (
                not length.isdigit()
                or len(length) > 6
                or int(length) > MAX_REQUEST_BYTES
                or b"transfer-encoding" in headers
            ):
                return await response(413, "请求大小无效")(scope, receive, send)
            if scope["path"].rstrip("/") in ("/v1/auth/login", "/v1/auth/redeem"):
                client = (scope.get("client") or ("local",))[0]
                current = monotonic()
                if len(self.attempts) >= 4096:
                    self.attempts = {
                        k: q
                        for k, q in self.attempts.items()
                        if q and q[-1] > current - 60
                    }
                attempts = self.attempts.setdefault(client, deque())
                while attempts and attempts[0] <= current - 60:
                    attempts.popleft()
                if len(attempts) >= 12 or len(self.attempts) > 4096:
                    return await response(429, "登录过于频繁，请稍后再试")(
                        scope, receive, send
                    )
                attempts.append(current)
        await self.app(scope, receive, send)

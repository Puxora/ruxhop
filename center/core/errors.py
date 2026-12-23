from fastapi.responses import JSONResponse
from loguru import logger


class Problem(Exception):
    def __init__(self, code: int, message: str, data: dict | None = None):
        self.code, self.message, self.data = code, message, data


def response(code=0, message="", data=None, headers=None):
    merged = {"Cache-Control": "no-store"}
    if headers:
        merged.update(headers)
    return JSONResponse(
        {"code": code, "message": message, "data": data or {}},
        status_code=code or 200,
        headers=merged,
    )


async def expected(request, exc):
    return response(exc.code, exc.message, exc.data)


async def invalid(request, exc):
    return response(422, "请求参数有误，请检查设备名称和账号信息")


async def unexpected(request, exc):
    logger.opt(exception=exc).error("处理设备请求时出现异常")
    return response(500, "服务暂时不可用，请稍后重试")


async def http_error(request, exc):
    return response(exc.status_code, "请求地址或方式无效")

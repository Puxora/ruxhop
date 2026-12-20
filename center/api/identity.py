from typing import Annotated

from fastapi import APIRouter, Cookie, Query

from config.settings import settings
from core.errors import response
from core.oauth import redirect
from schema.identity import Collect, StartLogin
from service import identity, providers

router = APIRouter(prefix="/v1/oauth")
Binding = Annotated[str | None, Cookie(alias=identity.COOKIE)]
State = Annotated[str, Query(pattern="^[0-9a-f]{64}$")]
Code = Annotated[str | None, Query(max_length=2048)]


@router.get("/options")
def options():
    return response(data={**providers.enabled(), "pool": settings.pool_enabled})


@router.post("/start")
def start(cmd: StartLogin):
    url, binding = identity.begin(cmd)
    result = response(data={"url": url})
    result.set_cookie(
        identity.COOKIE, binding, max_age=300, secure=True, httponly=True, samesite="lax"
    )
    return result


@router.get("/callback")
def callback(state: State, code: Code = None, binding: Binding = None):
    return redirect(*identity.callback("linuxdo", state, binding, code))


@router.get("/github/callback")
def github_callback(state: State, code: Code = None, binding: Binding = None):
    return redirect(*identity.callback("github", state, binding, code))


@router.get("/google/callback")
def google_callback(state: State, code: Code = None, binding: Binding = None):
    return redirect(*identity.callback("google", state, binding, code))


@router.post("/finish")
def finish(binding: Binding = None):
    result = response(data=identity.finish(binding))
    result.delete_cookie(identity.COOKIE, secure=True, httponly=True)
    return result


@router.post("/desktop/collect")
def collect(cmd: Collect):
    return response(data=identity.collect(cmd))

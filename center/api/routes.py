from fastapi import APIRouter, Header, Request

from core.errors import response
from schema.requests import Signed
from service.accounts import dispatch
from service.presence import wait_for_change
from service.relay import admit_device

router = APIRouter()


@router.get("/health")
def health():
    return response(data={"version": "0.5.10"})


@router.post("/internal/relay/authorize", include_in_schema=False)
def relay_admission(x_iroh_endpoint_id: str | None = Header(default=None)) -> bool:
    # Internal iroh-relay handshake. Only HTTP 200 with literal true grants access.
    return admit_device(x_iroh_endpoint_id)


@router.post("/v1/device/watch")
async def watch_devices(packet: Signed, request: Request):
    return response(data=await wait_for_change(packet, request.is_disconnected))


@router.post("/v1/auth/login")
@router.post("/v1/auth/redeem")
@router.post("/v1/auth/registration/get")
@router.post("/v1/pool/preference/update")
@router.post("/v1/device/list")
@router.post("/v1/device/rename")
@router.post("/v1/device/remove")
@router.post("/v1/grant/create")
@router.post("/v1/connection/create")
@router.post("/v1/connection/guest/create")
@router.post("/v1/connection/request")
@router.post("/v1/connection/get")
@router.post("/v1/connection/pending/get")
@router.post("/v1/connection/answer")
@router.post("/v1/oauth/link/confirm")
def directory(packet: Signed, request: Request):
    return response(data=dispatch(packet, request.scope["route"].path))

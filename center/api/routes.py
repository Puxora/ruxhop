from fastapi import APIRouter, Request
from core.errors import response
from schema.requests import Signed
from service.accounts import dispatch

router = APIRouter()


@router.get("/health")
def health():
    return response(data={"version": "0.2.0"})


@router.post("/v1/auth/login")
@router.post("/v1/auth/redeem")
@router.post("/v1/device/list")
@router.post("/v1/device/rename")
@router.post("/v1/device/remove")
@router.post("/v1/grant/create")
def directory(packet: Signed, request: Request):
    return response(data=dispatch(packet, request.scope["route"].path))

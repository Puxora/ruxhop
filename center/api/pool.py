from typing import Annotated

from fastapi import APIRouter, Header

from core.errors import response
from schema.pool import (
    Accounts,
    Admission,
    EnrollNode,
    Heartbeat,
    Invite,
    ManageNode,
    NodeMeta,
    Rate,
)
from service import pool

router = APIRouter(prefix="/v1/pool")
Auth = Annotated[str | None, Header()]


@router.post("/invite/create")
def invite(cmd: Invite, authorization: Auth = None):
    return response(data=pool.invite(authorization, cmd))


@router.post("/node/enroll")
def enroll(cmd: EnrollNode):
    return response(data=pool.enroll_node(cmd))


@router.post("/node/heartbeat")
def heartbeat(cmd: Heartbeat, authorization: Auth = None):
    return response(data=pool.heartbeat(authorization, cmd))


@router.post("/node/authorize")
def authorize(cmd: Admission, authorization: Auth = None):
    return response(data=pool.authorize(authorization, cmd))


@router.post("/node/update")
def manage(cmd: ManageNode, authorization: Auth = None):
    return response(data=pool.manage(authorization, cmd))


@router.post("/node/meta/update")
def update_meta(cmd: NodeMeta, authorization: Auth = None):
    return response(data=pool.update_meta(authorization, cmd))


@router.post("/account/list")
def accounts(cmd: Accounts, authorization: Auth = None):
    return response(data=pool.accounts(authorization, cmd))


@router.post("/account/update")
def update_rate(cmd: Rate, authorization: Auth = None):
    return response(data=pool.set_rate(authorization, cmd))


@router.post("/overview/get")
def overview(authorization: Auth = None):
    return response(data=pool.overview(authorization))


@router.get("/public/get")
def public_status():
    return response(
        data=pool.public_status(),
        headers={
            "Cache-Control": "public, max-age=30",
            "Access-Control-Allow-Origin": "*",
        },
    )

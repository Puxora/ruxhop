from typing import Annotated

from pydantic import Field

from schema.requests import Action, Enroll, Member, Token

ConnectionCode = Annotated[str, Field(pattern=r"^[0-9]{9}$")]


class JoinConnection(Enroll):
    code: ConnectionCode


class ReadConnection(Action):
    request: Token


class WatchConnection(Member):
    code: ConnectionCode


class DecideConnection(Member):
    request: Token
    accept: bool


class GuestConnection(Action):
    code: ConnectionCode
    ticket: str = Field(max_length=2048)
    guest_only: bool = True

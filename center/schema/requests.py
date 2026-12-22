from typing import Annotated, Literal

from pydantic import AfterValidator, BaseModel, ConfigDict, Field, SecretStr

Key = Annotated[str, Field(pattern="^[a-f0-9]{64}$")]
Token = Annotated[str, Field(pattern="^[a-f0-9]{32}$")]
Username = Annotated[str, Field(pattern="^[A-Za-z0-9_.-]{1,64}$")]


class Signed(BaseModel):
    model_config = ConfigDict(extra="forbid")
    id: Key
    signature: str = Field(pattern="^[a-f0-9]{128}$")
    body: str = Field(max_length=4096)


class Action(BaseModel):
    model_config = ConfigDict(extra="forbid")
    nonce: Token
    time: int


def safe_name(value: str) -> str:
    value = value.strip()
    if not value or len(value.encode()) > 96 or not value.isprintable():
        raise ValueError("设备名无效")
    return value


DeviceName = Annotated[str, AfterValidator(safe_name)]


class Enroll(Action):
    name: DeviceName
    kind: Literal["desktop", "web", "phone"]
    remember: bool = True


class Login(Enroll):
    username: Username
    password: SecretStr = Field(min_length=12, max_length=256)


class Redeem(Enroll):
    token: Key


class RegistrationStatus(Action):
    token: Key


class Member(Action):
    registration: Token


class Poll(Member):
    transferring: bool = False


class Watch(Member):
    cursor: Token
    announce: bool = False


class Remove(Member):
    target: Key


class Rename(Remove):
    name: DeviceName

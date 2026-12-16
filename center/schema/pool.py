from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, HttpUrl, field_validator

from config.settings import Settings
from schema.requests import Key, Member, Token, Username

Region = Annotated[str, Field(pattern=r"^[a-z0-9-]{0,32}$")]


class Strict(BaseModel):
    model_config = ConfigDict(extra="forbid")


class Invite(Strict):
    url: HttpUrl = Field(max_length=255)
    region: Region = ""

    @field_validator("url")
    @classmethod
    def origin(cls, value):
        return Settings.validate_relay(value)


class EnrollNode(Strict):
    invitation: Key
    credential: Key
    url: HttpUrl


class Heartbeat(Strict):
    capacity: int = Field(ge=2, le=100000)
    connections: int = Field(ge=0, le=100000)
    mbps: int = Field(ge=1, le=100000)
    used_bytes: int = Field(ge=0, le=2**63 - 1)
    quota_bytes: int = Field(ge=0, le=2**63 - 1)
    accepting: bool


class Admission(Strict):
    endpoint: Key


class ManageNode(Strict):
    id: Token
    action: Literal["drain", "pause", "resume", "revoke"]


class Accounts(Strict):
    after: Username | None = None


class Rate(Strict):
    username: Username
    mbps: int | None = Field(ge=1, le=10000)


class Preference(Member):
    community: bool
    region: Region = ""

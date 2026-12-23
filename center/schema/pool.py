from typing import Annotated, Literal
from urllib.parse import urlparse

from pydantic import BaseModel, ConfigDict, Field, HttpUrl, field_validator

from config.settings import Settings
from schema.requests import Key, Member, Token, Username

Region = Annotated[str, Field(pattern=r"^[a-z0-9-]{0,32}$")]


def _clean_text(value: str) -> str:
    return " ".join(value.strip().split())


def _validate_contributor_url(value: str) -> str:
    trimmed = value.strip()
    if not trimmed:
        return ""
    parsed = urlparse(trimmed)
    if (
        parsed.scheme not in ("http", "https")
        or not parsed.netloc
        or parsed.username is not None
        or parsed.password is not None
    ):
        raise ValueError("贡献者主页地址必须为合法的 http 或 https 链接")
    return trimmed


class Strict(BaseModel):
    model_config = ConfigDict(extra="forbid")


class Invite(Strict):
    url: HttpUrl = Field(max_length=255)
    region: Region = ""
    label: str = Field(default="", max_length=64)
    contributor: str = Field(default="", max_length=64)
    contributor_url: str = Field(default="", max_length=255)

    @field_validator("url")
    @classmethod
    def origin(cls, value):
        return Settings.validate_relay(value)

    @field_validator("label", "contributor")
    @classmethod
    def clean_meta(cls, value: str) -> str:
        return _clean_text(value)

    @field_validator("contributor_url")
    @classmethod
    def check_url(cls, value: str) -> str:
        return _validate_contributor_url(value)


class NodeMeta(Strict):
    id: Token
    region: Region = ""
    label: str = Field(default="", max_length=64)
    contributor: str = Field(default="", max_length=64)
    contributor_url: str = Field(default="", max_length=255)

    @field_validator("label", "contributor")
    @classmethod
    def clean_meta(cls, value: str) -> str:
        return _clean_text(value)

    @field_validator("contributor_url")
    @classmethod
    def check_url(cls, value: str) -> str:
        return _validate_contributor_url(value)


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
    query: str = Field(default="", max_length=64)
    filter: Literal["all", "custom_rate", "blocked"] = "all"

    @field_validator("query")
    @classmethod
    def clean_query(cls, value: str) -> str:
        return value.strip()


class Rate(Strict):
    username: Username
    mbps: int | None = Field(default=None, ge=1, le=10000)
    blocked: bool | None = None


class Preference(Member):
    community: bool
    region: Region = ""

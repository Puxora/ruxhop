from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, SecretStr, model_validator

from schema.requests import Key, Member

Provider = Literal["linuxdo", "github", "google"]


class StartLogin(BaseModel):
    model_config = ConfigDict(extra="forbid")
    provider: Provider = "linuxdo"
    web: bool = False
    challenge: Key | None = None
    link_device: Key | None = None

    @model_validator(mode="after")
    def valid_target(self):
        if self.web and self.challenge:
            raise ValueError("网页授权不能指定桌面接收端")
        if self.link_device and not (self.web or self.challenge):
            raise ValueError("请从已登录设备发起绑定")
        return self


class Collect(BaseModel):
    model_config = ConfigDict(extra="forbid")
    ticket: Key
    verifier: Key


class ConfirmLink(Member):
    provider: Provider
    proof: Key


class AccessToken(BaseModel):
    access_token: SecretStr = Field(min_length=1)


def display_handle(*values: str | None) -> str | None:
    for raw in values:
        if raw:
            cleaned = "".join(ch for ch in raw.strip() if ord(ch) >= 32 and ord(ch) != 127)[:64]
            if cleaned:
                return cleaned
    return None


class GoogleProfile(BaseModel):
    sub: str = Field(min_length=1, max_length=255, pattern=r"^[\x21-\x7E]+$")
    name: str | None = None


class Profile(BaseModel):
    id: int = Field(gt=0, strict=True)
    active: bool
    username: str | None = None
    login: str | None = None
    name: str | None = None

    def handle(self, provider: Provider) -> str | None:
        primary = self.login if provider == "github" else self.username
        return display_handle(primary, self.name)

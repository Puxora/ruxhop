from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, SecretStr, model_validator

from schema.requests import Key, Member

Provider = Literal["linuxdo", "github"]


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


class Profile(BaseModel):
    id: int = Field(gt=0, strict=True)
    active: bool

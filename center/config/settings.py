from pathlib import Path

from pydantic import Field, HttpUrl, field_validator
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_prefix="RUXHOP_", env_file=".env", extra="ignore")
    database_url: str = "sqlite:///./data/ruxhop.db"
    static_dir: Path = Path("web")
    lease_seconds: int = Field(86400, ge=60, le=86400)
    bundled_relay: bool = False
    relay_url: HttpUrl | None = None

    @field_validator("relay_url", mode="before")
    @classmethod
    def empty_relay(cls, value):
        return None if value == "" else value

    @field_validator("relay_url")
    @classmethod
    def validate_relay(cls, value: HttpUrl | None) -> HttpUrl | None:
        if value is not None and (
            value.scheme != "https"
            or value.username is not None
            or value.password is not None
            or value.query is not None
            or value.fragment is not None
            or value.path != "/"
            or value.port == 0
        ):
            raise ValueError("中继地址必须为 HTTPS 源地址，不能包含凭据、路径、查询参数或片段")
        return value

    @property
    def relay(self) -> str | None:
        if self.bundled_relay:
            return "same-origin"
        return str(self.relay_url) if self.relay_url else None


settings = Settings()

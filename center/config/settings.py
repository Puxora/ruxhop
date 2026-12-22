from pathlib import Path

from pydantic import Field, HttpUrl, SecretStr, field_validator, model_validator
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    model_config = SettingsConfigDict(
        env_prefix="RUXHOP_", env_file=".env", extra="ignore", hide_input_in_errors=True
    )
    database_url: str = "sqlite:///./data/ruxhop.db"
    static_dir: Path = Path("web")
    lease_seconds: int = Field(86400, ge=60, le=86400)
    bundled_relay: bool = False
    relay_url: HttpUrl | None = None

    public_url: HttpUrl | None = None
    redis_url: SecretStr | None = None
    pool_enabled: bool = False
    pool_admin_token: SecretStr | None = Field(default=None, min_length=32)
    account_mbps: int = Field(default=4, ge=1, le=10000)
    linuxdo_client_id: str | None = None
    linuxdo_client_secret: SecretStr | None = None
    github_client_id: str | None = None
    github_client_secret: SecretStr | None = None
    google_client_id: str | None = None
    google_client_secret: SecretStr | None = None

    @model_validator(mode="after")
    def deployment(self):
        if self.pool_enabled and (not self.relay_url or self.bundled_relay):
            raise ValueError("共享池需要独立的官方中继地址，不能与内置私有中继混用")
        for name, client, secret in (
            ("LINUX DO", self.linuxdo_client_id, self.linuxdo_client_secret),
            ("GitHub", self.github_client_id, self.github_client_secret),
            ("Google", self.google_client_id, self.google_client_secret),
        ):
            if (client or secret) and not (self.public_url and client and secret):
                raise ValueError(f"请完整配置 {name} 应用和设备中心公网地址")
        return self

    @field_validator(
        "relay_url",
        "public_url",
        "pool_admin_token",
        "redis_url",
        "linuxdo_client_id",
        "linuxdo_client_secret",
        "github_client_id",
        "github_client_secret",
        "google_client_id",
        "google_client_secret",
        mode="before",
    )
    @classmethod
    def empty_optional(cls, value):
        return None if isinstance(value, str) and not value.strip() else value

    @field_validator("relay_url", "public_url")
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
            raise ValueError("服务地址必须为 HTTPS 源地址，不能包含凭据、路径、查询参数或片段")
        return value

    @property
    def relay(self) -> str | None:
        if self.bundled_relay:
            return "same-origin"
        return str(self.relay_url) if self.relay_url else None


settings = Settings()

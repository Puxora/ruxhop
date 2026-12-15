from pathlib import Path

from pydantic import Field
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_prefix="RUXHOP_", env_file=".env")
    database_url: str = "sqlite:///./data/ruxhop.db"
    static_dir: Path = Path("web")
    lease_seconds: int = Field(86400, ge=60, le=86400)


settings = Settings()

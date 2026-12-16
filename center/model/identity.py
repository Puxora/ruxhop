from sqlalchemy import BigInteger, ForeignKey, String, UniqueConstraint
from sqlalchemy.orm import Mapped, mapped_column

from model.tables import Base


class ExternalIdentity(Base):
    """Original 0.5.0 Linux DO accounts. Retained for upgrades."""

    __tablename__ = "external_identities"
    subject: Mapped[str] = mapped_column(String(96), primary_key=True)
    username: Mapped[str] = mapped_column(ForeignKey("accounts.username"), unique=True)


class LinkedIdentity(Base):
    __tablename__ = "linked_identities"
    __table_args__ = (UniqueConstraint("username", "provider"),)
    subject: Mapped[str] = mapped_column(String(96), primary_key=True)
    username: Mapped[str] = mapped_column(ForeignKey("accounts.username"))
    provider: Mapped[str] = mapped_column(String(16))
    handle: Mapped[str | None] = mapped_column(String(64), default=None)


class OAuthFlow(Base):
    """Only hashed, time-limited capabilities are persisted, never provider tokens."""

    __tablename__ = "oauth_flows"
    digest: Mapped[str] = mapped_column(String(64), primary_key=True)
    until: Mapped[int] = mapped_column(BigInteger, index=True)
    provider: Mapped[str] = mapped_column(String(16))
    web: Mapped[bool]
    challenge: Mapped[str | None] = mapped_column(String(64))
    link_device: Mapped[str | None] = mapped_column(String(64))
    subject: Mapped[str | None] = mapped_column(String(96))
    handle: Mapped[str | None] = mapped_column(String(64), default=None)
    username: Mapped[str | None] = mapped_column(ForeignKey("accounts.username"))

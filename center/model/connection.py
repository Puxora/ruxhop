from sqlalchemy import BigInteger, Boolean, String, UniqueConstraint
from sqlalchemy.orm import Mapped, mapped_column

from model.tables import Base


class ConnectionInvite(Base):
    __tablename__ = "connection_invites"
    __table_args__ = (UniqueConstraint("issuer", "purpose"),)

    id: Mapped[str] = mapped_column(String(32), primary_key=True)
    code: Mapped[str] = mapped_column(String(9), unique=True)
    issuer: Mapped[str] = mapped_column(String(64))
    purpose: Mapped[str] = mapped_column(String(8))
    registration: Mapped[str | None] = mapped_column(String(32))
    ticket: Mapped[str | None] = mapped_column(String(2048))
    until: Mapped[int] = mapped_column(BigInteger, index=True)
    available: Mapped[bool] = mapped_column(Boolean, default=True)


class ConnectionRequest(Base):
    __tablename__ = "connection_requests"
    __table_args__ = (UniqueConstraint("invite", "device"),)

    id: Mapped[str] = mapped_column(String(32), primary_key=True)
    invite: Mapped[str] = mapped_column(String(32), index=True)
    device: Mapped[str] = mapped_column(String(64))
    name: Mapped[str] = mapped_column(String(96))
    kind: Mapped[str] = mapped_column(String(16))
    remember: Mapped[bool] = mapped_column(Boolean)
    verify: Mapped[str] = mapped_column(String(6))
    until: Mapped[int] = mapped_column(BigInteger, index=True)
    state: Mapped[str] = mapped_column(String(8), default="pending")
    registration: Mapped[str | None] = mapped_column(String(32))

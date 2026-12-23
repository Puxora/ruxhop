from sqlalchemy import BigInteger, ForeignKey, String
from sqlalchemy.orm import Mapped, mapped_column

from model.tables import Base


class RelayNode(Base):
    __tablename__ = "relay_nodes"
    id: Mapped[str] = mapped_column(String(32), primary_key=True)
    url: Mapped[str] = mapped_column(String(255), unique=True)
    region: Mapped[str] = mapped_column(String(32))
    label: Mapped[str] = mapped_column(String(64), default="")
    contributor: Mapped[str] = mapped_column(String(64), default="")
    contributor_url: Mapped[str] = mapped_column(String(255), default="")
    invitation: Mapped[str | None] = mapped_column(String(64), unique=True)
    invite_until: Mapped[int] = mapped_column(BigInteger)
    credential: Mapped[str | None] = mapped_column(String(64), unique=True)
    state: Mapped[str] = mapped_column(String(12), default="pending")
    last: Mapped[int] = mapped_column(BigInteger, default=0)
    connections: Mapped[int] = mapped_column(default=0)
    capacity: Mapped[int] = mapped_column(default=0)
    mbps: Mapped[int] = mapped_column(default=0)
    used_bytes: Mapped[int] = mapped_column(BigInteger, default=0)
    quota_bytes: Mapped[int] = mapped_column(BigInteger, default=0)
    accepting: Mapped[bool] = mapped_column(default=False)


class RelayPreference(Base):
    __tablename__ = "relay_preferences"
    username: Mapped[str] = mapped_column(ForeignKey("accounts.username"), primary_key=True)
    community: Mapped[bool] = mapped_column(default=False)
    region: Mapped[str] = mapped_column(String(32), default="")
    node_id: Mapped[str | None] = mapped_column(ForeignKey("relay_nodes.id"), index=True)
    until: Mapped[int] = mapped_column(BigInteger, default=0, index=True)
    rate_override: Mapped[int | None] = mapped_column()
    blocked: Mapped[bool] = mapped_column(default=False)
    busy_until: Mapped[int] = mapped_column(BigInteger, default=0)
    # A random alias specific to one assignment. No account name is disclosed.
    alias: Mapped[str] = mapped_column(String(32))

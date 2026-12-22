from sqlalchemy import BigInteger, ForeignKey, String
from sqlalchemy.orm import DeclarativeBase, Mapped, mapped_column


class Base(DeclarativeBase):
    pass


class Account(Base):
    __tablename__ = "accounts"
    username: Mapped[str] = mapped_column(String(64), primary_key=True)
    password_hash: Mapped[str] = mapped_column(String(256))


class Device(Base):
    __tablename__ = "devices"
    id: Mapped[str] = mapped_column(String(64), primary_key=True)
    username: Mapped[str] = mapped_column(ForeignKey("accounts.username"), index=True)
    registration: Mapped[str] = mapped_column(String(32))
    login_provider: Mapped[str | None] = mapped_column(String(16))
    name: Mapped[str] = mapped_column(String(96))
    kind: Mapped[str] = mapped_column(String(16))
    last: Mapped[int] = mapped_column(BigInteger)
    until: Mapped[int] = mapped_column(BigInteger, default=0)


class Grant(Base):
    __tablename__ = "grants"
    digest: Mapped[str] = mapped_column(String(64), primary_key=True)
    username: Mapped[str] = mapped_column(ForeignKey("accounts.username"))
    issuer: Mapped[str] = mapped_column(String(64))
    login_provider: Mapped[str | None] = mapped_column(String(16))
    until: Mapped[int] = mapped_column(BigInteger)


class RegistrationReceipt(Base):
    __tablename__ = "registration_receipts"
    grant_digest: Mapped[str] = mapped_column(String(64), primary_key=True)
    device_id: Mapped[str] = mapped_column(String(64))
    registration: Mapped[str] = mapped_column(String(32))
    until: Mapped[int] = mapped_column(BigInteger, index=True)


class UsedNonce(Base):
    __tablename__ = "used_nonces"
    nonce: Mapped[str] = mapped_column(String(32), primary_key=True)
    until: Mapped[int] = mapped_column(BigInteger, index=True)

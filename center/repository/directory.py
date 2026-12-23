from contextlib import contextmanager
from pathlib import Path
from threading import Lock
from time import monotonic

from sqlalchemy import create_engine, delete, select
from sqlalchemy.engine import make_url
from sqlalchemy.orm import Session

from config.settings import settings
from core import shared
from model.tables import Account, Base, Device, Grant, RegistrationReceipt, UsedNonce
from repository.connection import ConnectionStore
from repository.identity import IdentityStore, ensure_identity_columns, import_legacy_identities
from repository.pool import PoolStore, ensure_pool_columns

url = make_url(settings.database_url)
engine = create_engine(
    url,
    pool_pre_ping=True,
    hide_parameters=True,
    connect_args={"timeout": 15} if url.get_backend_name() == "sqlite" else {},
)
_sweep = Lock()
_next_cleanup = 0.0


def initialize():
    if engine.dialect.name == "sqlite" and url.database:
        Path(url.database).parent.mkdir(parents=True, exist_ok=True)
    with engine.begin() as connection:
        if engine.dialect.name == "sqlite":
            connection.exec_driver_sql("PRAGMA journal_mode=WAL")
        elif engine.dialect.name == "postgresql":
            connection.exec_driver_sql("SELECT pg_advisory_xact_lock(168522123)")
        Base.metadata.create_all(connection)
        ensure_identity_columns(connection)
        ensure_pool_columns(connection)
        import_legacy_identities(connection)


def has_active_device(endpoint_id: str, at: int) -> bool:
    with Session(engine) as db:
        device = db.get(Device, endpoint_id)
        return bool(device and (not device.until or device.until > at))


@contextmanager
def transaction(write=True):
    with Session(engine) as db, db.begin():
        if write and engine.dialect.name == "sqlite":
            db.connection().exec_driver_sql("BEGIN IMMEDIATE")
        yield Directory(db)


class Directory(PoolStore, IdentityStore, ConnectionStore):
    def __init__(self, db: Session):
        self.db = db

    def get_account(self, username, lock=False):
        return self.db.get(Account, username, with_for_update=lock)

    def get_device(self, key):
        return self.db.get(Device, key, populate_existing=True)

    def list_devices(self, username, at):
        return self.db.scalars(
            select(Device)
            .where(Device.username == username, (Device.until == 0) | (Device.until > at))
            .order_by(Device.id)
        ).all()

    def save(self, record):
        self.db.add(record)
        self.db.flush()

    def forget(self, device):
        self.db.execute(delete(Grant).where(Grant.issuer == device.id))
        self.forget_connection_invites(device)
        self.db.delete(device)
        self.db.flush()

    def clear_account(self, username):
        self.revoke_sessions(username)
        for table in (Grant, Device):
            self.db.execute(delete(table).where(table.username == username))

    def consume(self, digest, now):
        return self.db.execute(
            delete(Grant)
            .where(Grant.digest == digest, Grant.until > now)
            .returning(Grant.username, Grant.login_provider)
        ).one_or_none()

    def grant_available(self, grant_digest, at):
        return self.db.scalar(
            select(Grant.digest).where(Grant.digest == grant_digest, Grant.until > at)
        ) is not None

    def registered_device(self, grant_digest, device_id, at):
        return self.db.scalar(
            select(Device)
            .join(RegistrationReceipt, RegistrationReceipt.device_id == Device.id)
            .where(
                RegistrationReceipt.grant_digest == grant_digest,
                RegistrationReceipt.until > at,
                Device.id == device_id,
                Device.registration == RegistrationReceipt.registration,
                (Device.until == 0) | (Device.until > at),
            )
        )

    def new_grant(self, grant):
        self.db.execute(delete(Grant).where(Grant.issuer == grant.issuer))
        self.save(grant)

    def register_nonce(self, nonce, now, until):
        global _next_cleanup
        with _sweep:
            due = monotonic() >= _next_cleanup
            if due:
                _next_cleanup = monotonic() + 60
        if due:
            self.sweep_sessions(now)
            self.sweep_connections(now)
            for table in (UsedNonce, Grant, RegistrationReceipt):
                self.db.execute(delete(table).where(table.until <= now))
            self.db.execute(delete(Device).where(Device.until > 0, Device.until <= now))
        if settings.redis_url:
            return shared.claim_nonce(nonce, until - now)
        if self.db.get(UsedNonce, nonce):
            return False
        self.save(UsedNonce(nonce=nonce, until=until))
        return True

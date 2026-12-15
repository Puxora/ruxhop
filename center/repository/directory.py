from contextlib import contextmanager
from pathlib import Path

from sqlalchemy import create_engine, delete, select
from sqlalchemy.engine import make_url
from sqlalchemy.orm import Session

from config.settings import settings
from model.tables import Account, Base, Device, Grant, UsedNonce

url = make_url(settings.database_url)
engine = create_engine(url, pool_pre_ping=True, hide_parameters=True)


def initialize():
    if engine.dialect.name == "sqlite" and url.database:
        Path(url.database).parent.mkdir(parents=True, exist_ok=True)
    Base.metadata.create_all(engine)


def has_active_device(endpoint_id: str, at: int) -> bool:
    with Session(engine) as db:
        device = db.get(Device, endpoint_id)
        return bool(device and (not device.until or device.until > at))


@contextmanager
def transaction():
    with Session(engine) as db, db.begin():
        if engine.dialect.name == "sqlite":
            db.connection().exec_driver_sql("BEGIN IMMEDIATE")
        yield Directory(db)


class Directory:
    def __init__(self, db: Session):
        self.db = db

    def get_account(self, username, lock=False):
        return self.db.get(Account, username, with_for_update=lock)

    def get_device(self, key):
        return self.db.get(Device, key, populate_existing=True)

    def list_devices(self, username):
        return self.db.scalars(
            select(Device).where(Device.username == username).order_by(Device.id)
        ).all()

    def save(self, record):
        self.db.add(record)
        self.db.flush()

    def forget(self, device):
        self.db.execute(delete(Grant).where(Grant.issuer == device.id))
        self.db.delete(device)
        self.db.flush()

    def clear_account(self, username):
        for table in (Grant, Device):
            self.db.execute(delete(table).where(table.username == username))

    def consume(self, digest, now):
        return self.db.scalar(
            delete(Grant)
            .where(Grant.digest == digest, Grant.until > now)
            .returning(Grant.username)
        )

    def new_grant(self, grant):
        self.db.execute(delete(Grant).where(Grant.issuer == grant.issuer))
        self.save(grant)

    def register_nonce(self, nonce, now, until):
        for table in (UsedNonce, Grant):
            self.db.execute(delete(table).where(table.until <= now))
        self.db.execute(delete(Device).where(Device.until > 0, Device.until <= now))
        if self.db.get(UsedNonce, nonce):
            return False
        self.save(UsedNonce(nonce=nonce, until=until))
        return True

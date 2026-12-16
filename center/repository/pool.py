from sqlalchemy import func, select, update

from model.pool import RelayNode, RelayPreference
from model.tables import Account, Device


class PoolStore:
    def node(self, node_id, lock=False):
        return self.db.get(RelayNode, node_id, with_for_update=lock, populate_existing=True)

    def by_url(self, url):
        return self.db.scalar(select(RelayNode).where(RelayNode.url == url).with_for_update())

    def authenticate_node(self, credential, lock=False):
        query = select(RelayNode).where(RelayNode.credential == credential)
        return self.db.scalar(query.with_for_update() if lock else query)

    def preference(self, username):
        return self.db.get(RelayPreference, username)

    def nodes(self):
        return self.db.scalars(select(RelayNode).order_by(RelayNode.id)).all()

    def active_routes(self, at):
        rows = self.db.execute(
            select(RelayPreference.node_id, func.count())
            .where(RelayPreference.until > at, RelayPreference.node_id.is_not(None))
            .group_by(RelayPreference.node_id)
        )
        return dict(rows.all())

    def detach(self, node_id):
        self.db.execute(
            update(RelayPreference)
            .where(RelayPreference.node_id == node_id)
            .values(node_id=None, until=0)
        )

    def accounts(self, after, at, limit):
        query = (
            select(
                Account.username,
                func.count(Device.id).label("devices"),
                RelayPreference.rate_override,
                RelayPreference.community,
            )
            .outerjoin(
                Device,
                (Device.username == Account.username) & ((Device.until == 0) | (Device.until > at)),
            )
            .outerjoin(RelayPreference, RelayPreference.username == Account.username)
            .group_by(Account.username, RelayPreference.rate_override, RelayPreference.community)
            .order_by(Account.username)
            .limit(limit)
        )
        if after:
            query = query.where(Account.username > after)
        return self.db.execute(query).all()

    def totals(self, at):
        return {
            "accounts": self.db.scalar(select(func.count()).select_from(Account)),
            "devices": self.db.scalar(
                select(func.count())
                .select_from(Device)
                .where((Device.until == 0) | (Device.until > at))
            ),
        }

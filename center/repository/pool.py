from sqlalchemy import func, inspect, or_, select, update

from model.identity import LinkedIdentity
from model.pool import RelayNode, RelayPreference
from model.tables import Account, Device


def ensure_pool_columns(connection):
    inspector = inspect(connection)
    node_cols = {col["name"] for col in inspector.get_columns("relay_nodes")}
    for field, length in (("label", 64), ("contributor", 64), ("contributor_url", 255)):
        if field not in node_cols:
            connection.exec_driver_sql(
                f"ALTER TABLE relay_nodes ADD COLUMN {field} VARCHAR({length}) NOT NULL DEFAULT ''"
            )
    pref_cols = {col["name"] for col in inspector.get_columns("relay_preferences")}
    if "blocked" not in pref_cols:
        connection.exec_driver_sql(
            "ALTER TABLE relay_preferences ADD COLUMN blocked BOOLEAN NOT NULL DEFAULT FALSE"
        )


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

    def accounts(self, after, at, limit, query="", filter_mode="all"):
        stmt = (
            select(
                Account.username,
                func.count(Device.id).label("devices"),
                func.max(Device.last).label("last_active"),
                RelayPreference.rate_override,
                RelayPreference.community,
                RelayPreference.blocked,
            )
            .outerjoin(
                Device,
                (Device.username == Account.username) & ((Device.until == 0) | (Device.until > at)),
            )
            .outerjoin(RelayPreference, RelayPreference.username == Account.username)
            .group_by(
                Account.username,
                RelayPreference.rate_override,
                RelayPreference.community,
                RelayPreference.blocked,
            )
            .order_by(Account.username)
            .limit(limit)
        )
        if query:
            pattern = f"%{query.lower()}%"
            linked_match = (
                select(LinkedIdentity.username)
                .where(
                    LinkedIdentity.username == Account.username,
                    func.lower(func.coalesce(LinkedIdentity.handle, "")).like(pattern),
                )
                .exists()
            )
            stmt = stmt.where(or_(func.lower(Account.username).like(pattern), linked_match))
        if filter_mode == "custom_rate":
            stmt = stmt.where(RelayPreference.rate_override.is_not(None))
        elif filter_mode == "blocked":
            stmt = stmt.where(RelayPreference.blocked.is_(True))
        if after:
            stmt = stmt.where(Account.username > after)
        return self.db.execute(stmt).all()

    def identities_for(self, usernames):
        if not usernames:
            return {}
        rows = self.db.execute(
            select(
                LinkedIdentity.username,
                LinkedIdentity.provider,
                LinkedIdentity.handle,
            ).where(LinkedIdentity.username.in_(usernames))
        ).all()
        result = {}
        for username, provider, handle in rows:
            result.setdefault(username, []).append({"provider": provider, "handle": handle or ""})
        return result

    def totals(self, at):
        day_ago = at - 86400
        return {
            "accounts": self.db.scalar(select(func.count()).select_from(Account)) or 0,
            "devices": (
                self.db.scalar(
                    select(func.count())
                    .select_from(Device)
                    .where((Device.until == 0) | (Device.until > at))
                )
                or 0
            ),
            "active_accounts_24h": (
                self.db.scalar(
                    select(func.count(func.distinct(Device.username)))
                    .select_from(Device)
                    .where(Device.last >= day_ago, (Device.until == 0) | (Device.until > at))
                )
                or 0
            ),
            "blocked_accounts": (
                self.db.scalar(
                    select(func.count())
                    .select_from(RelayPreference)
                    .where(RelayPreference.blocked.is_(True))
                )
                or 0
            ),
            "custom_rate_accounts": (
                self.db.scalar(
                    select(func.count())
                    .select_from(RelayPreference)
                    .where(RelayPreference.rate_override.is_not(None))
                )
                or 0
            ),
        }

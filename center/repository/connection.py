from sqlalchemy import delete, select
from sqlalchemy.exc import IntegrityError

from model.connection import ConnectionInvite, ConnectionRequest


class ConnectionStore:
    def connection_invite(self, code, lock=False):
        query = select(ConnectionInvite).where(ConnectionInvite.code == code)
        return self.db.scalar(query.with_for_update() if lock else query)

    def connection_by_id(self, invite_id, lock=False):
        return self.db.get(ConnectionInvite, invite_id, with_for_update=lock, populate_existing=lock)

    def replace_connection_invite(self, invite):
        try:
            with self.db.begin_nested():
                self.db.execute(delete(ConnectionInvite).where(
                    ConnectionInvite.issuer == invite.issuer,
                    ConnectionInvite.purpose == invite.purpose,
                ))
                self.save(invite)
            return True
        except IntegrityError:
            return False

    def forget_connection_invites(self, device):
        self.db.execute(delete(ConnectionInvite).where(
            ConnectionInvite.issuer == device.id,
            ConnectionInvite.registration == device.registration,
        ))

    def connection_request(self, request_id, lock=False):
        return self.db.get(ConnectionRequest, request_id, with_for_update=lock, populate_existing=lock)

    def connection_for_device(self, invite_id, device):
        return self.db.scalar(select(ConnectionRequest).where(
            ConnectionRequest.invite == invite_id,
            ConnectionRequest.device == device,
        ))

    def pending_connections(self, invite_id):
        return self.db.scalars(select(ConnectionRequest).where(
            ConnectionRequest.invite == invite_id,
            ConnectionRequest.state == "pending",
        ).order_by(ConnectionRequest.id)).all()

    def sweep_connections(self, at):
        for table in (ConnectionRequest, ConnectionInvite):
            self.db.execute(delete(table).where(table.until <= at))

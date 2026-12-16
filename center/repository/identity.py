from sqlalchemy import delete, insert, inspect, literal, select

from model.identity import ExternalIdentity, LinkedIdentity, OAuthFlow


def ensure_identity_columns(connection):
    inspector = inspect(connection)
    additions = (
        ("linked_identities", "handle", 64),
        ("oauth_flows", "handle", 64),
        ("devices", "login_provider", 16),
        ("grants", "login_provider", 16),
    )
    for table, field, length in additions:
        columns = {col["name"] for col in inspector.get_columns(table)}
        if field not in columns:
            connection.exec_driver_sql(f"ALTER TABLE {table} ADD COLUMN {field} VARCHAR({length})")


def import_legacy_identities(connection):
    # Keep the legacy table untouched. The unique username constraint there
    # permits just one provider, so copy the original subjects idempotently.
    legacy = select(ExternalIdentity.subject, ExternalIdentity.username, literal("linuxdo")).where(
        ExternalIdentity.subject.startswith("linuxdo:"),
        ~select(LinkedIdentity.subject)
        .where(LinkedIdentity.subject == ExternalIdentity.subject)
        .exists(),
    )
    connection.execute(
        insert(LinkedIdentity).from_select(["subject", "username", "provider"], legacy)
    )


class IdentityStore:
    def identity(self, subject):
        return self.db.get(LinkedIdentity, subject)

    def providers(self, username):
        return set(
            self.db.scalars(
                select(LinkedIdentity.provider).where(LinkedIdentity.username == username)
            )
        )

    def identities(self, username):
        rows = self.db.execute(
            select(LinkedIdentity.provider, LinkedIdentity.handle).where(
                LinkedIdentity.username == username
            )
        ).all()
        return {provider: handle for provider, handle in rows if handle}

    def take_flow(self, digest, at):
        flow = self.db.scalar(
            delete(OAuthFlow)
            .where(OAuthFlow.digest == digest, OAuthFlow.until > at)
            .returning(OAuthFlow)
        )

        if flow:
            self.db.expunge(flow)
        return flow

    def sweep_sessions(self, at):
        self.db.execute(delete(OAuthFlow).where(OAuthFlow.until <= at))

    def revoke_sessions(self, username):
        self.db.execute(delete(OAuthFlow).where(OAuthFlow.username == username))

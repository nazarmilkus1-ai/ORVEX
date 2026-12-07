//! PostgreSQL adapters for ORVEX application ports.

use async_trait::async_trait;
use orvex_application::{RepositoryError, ServerRepository};
use orvex_domain::{AccountId, ConnectionState, Server, ServerId, ServerName};
use sqlx::{postgres::PgPoolOptions, FromRow, PgPool};
use uuid::Uuid;

/// PostgreSQL-backed implementation of the server repository.
#[derive(Clone, Debug)]
pub struct PostgresServerRepository {
    pool: PgPool,
}

#[derive(FromRow)]
struct ServerRow {
    id: Uuid,
    account_id: Uuid,
    name: String,
    connection_state: String,
    version: i64,
}

impl PostgresServerRepository {
    /// Creates a connection pool for the supplied PostgreSQL URL.
    ///
    /// # Errors
    ///
    /// Returns an error when PostgreSQL cannot be reached or the pool cannot be created.
    pub async fn connect(database_url: &str, max_connections: u32) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(database_url)
            .await?;

        Ok(Self { pool })
    }

    /// Creates a repository from an existing pool.
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Applies all embedded database migrations.
    ///
    /// # Errors
    ///
    /// Returns an error when a migration fails.
    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!("./migrations").run(&self.pool).await
    }

    fn map_row(row: ServerRow) -> Result<Server, RepositoryError> {
        let name = ServerName::new(row.name).map_err(|_| RepositoryError::Unavailable)?;

        let state = match row.connection_state.as_str() {
            "offline" => ConnectionState::Offline,
            "reconnecting" => ConnectionState::Reconnecting,
            "online" => ConnectionState::Online,
            "error" => ConnectionState::Error,
            "stale" => ConnectionState::Stale,
            _ => return Err(RepositoryError::Unavailable),
        };

        Server::restore(
            AccountId(row.account_id),
            ServerId(row.id),
            name,
            state,
            row.version,
        )
        .map_err(|_| RepositoryError::Unavailable)
    }

    fn state_as_str(state: ConnectionState) -> &'static str {
        match state {
            ConnectionState::Offline => "offline",
            ConnectionState::Reconnecting => "reconnecting",
            ConnectionState::Online => "online",
            ConnectionState::Error => "error",
            ConnectionState::Stale => "stale",
        }
    }
}

#[async_trait]
impl ServerRepository for PostgresServerRepository {
    async fn insert(
        &self,
        account_id: AccountId,
        server: Server,
    ) -> Result<(), RepositoryError> {
        if server.account_id() != account_id || server.version() != 0 {
            return Err(RepositoryError::Conflict);
        }

        let result = sqlx::query(
            "INSERT INTO servers (id, account_id, name, connection_state) VALUES ($1, $2, $3, $4)",
        )
        .bind(server.id().0)
        .bind(account_id.0)
        .bind(server.name().as_str())
        .bind(Self::state_as_str(server.connection_state()))
        .execute(&self.pool)
        .await;

        match result {
            Ok(_) => Ok(()),
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                Err(RepositoryError::Duplicate)
            }
            Err(_) => Err(RepositoryError::Unavailable),
        }
    }

    async fn find_by_id(
        &self,
        account_id: AccountId,
        server_id: ServerId,
    ) -> Result<Option<Server>, RepositoryError> {
        let row = sqlx::query_as::<_, ServerRow>(
            "SELECT id, account_id, name, connection_state, version \
             FROM servers WHERE account_id = $1 AND id = $2",
        )
        .bind(account_id.0)
        .bind(server_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        row.map(Self::map_row).transpose()
    }

    async fn save(&self, account_id: AccountId, server: Server) -> Result<Server, RepositoryError> {
        if server.account_id() != account_id {
            return Err(RepositoryError::Conflict);
        }

        let new_version = sqlx::query_scalar::<_, i64>(
            "UPDATE servers
             SET name = $3,
                 connection_state = $4,
                 version = version + 1,
                 updated_at = NOW()
             WHERE account_id = $1 AND id = $2 AND version = $5
             RETURNING version",
        )
        .bind(account_id.0)
        .bind(server.id().0)
        .bind(server.name().as_str())
        .bind(Self::state_as_str(server.connection_state()))
        .bind(server.version())
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| RepositoryError::Unavailable)?
        .ok_or(RepositoryError::Conflict)?;

        server
            .with_version(new_version)
            .map_err(|_| RepositoryError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_server(account_id: AccountId) -> Server {
        Server::new(
            account_id,
            ServerId::new(),
            ServerName::new("Integration server").expect("valid test name"),
        )
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn persists_and_reads_servers_with_account_scope(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();
        let another_account = AccountId::new();
        let server = test_server(account_id);

        repository
            .insert(account_id, server.clone())
            .await
            .expect("server should be inserted");

        let loaded = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");

        assert_eq!(loaded.id(), server.id());
        assert_eq!(loaded.account_id(), account_id);
        assert_eq!(loaded.name().as_str(), "Integration server");
        assert_eq!(loaded.connection_state(), ConnectionState::Offline);
        assert_eq!(loaded.version(), 0);

        let hidden = repository
            .find_by_id(another_account, server.id())
            .await
            .expect("repository should be available");
        assert!(hidden.is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn restores_every_connection_state(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();

        for state in [
            ConnectionState::Offline,
            ConnectionState::Reconnecting,
            ConnectionState::Online,
            ConnectionState::Error,
            ConnectionState::Stale,
        ] {
            let mut server = test_server(account_id);
            if state != ConnectionState::Offline {
                match state {
                    ConnectionState::Reconnecting => {
                        server.transition_connection(ConnectionState::Reconnecting)
                            .expect("offline can reconnect");
                    }
                    ConnectionState::Online => {
                        server.transition_connection(ConnectionState::Online)
                            .expect("offline can become online");
                    }
                    ConnectionState::Error => {
                        server.transition_connection(ConnectionState::Error)
                            .expect("offline can enter error");
                    }
                    ConnectionState::Stale => {
                        server.transition_connection(ConnectionState::Reconnecting)
                            .expect("offline can reconnect");
                        server.transition_connection(ConnectionState::Stale)
                            .expect("reconnecting can become stale");
                    }
                    ConnectionState::Offline => {}
                }
            }

            repository
                .insert(account_id, server.clone())
                .await
                .expect("server should be inserted");

            let loaded = repository
                .find_by_id(account_id, server.id())
                .await
                .expect("repository should be available")
                .expect("server should exist");

            assert_eq!(loaded.connection_state(), state);
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn rejects_insert_with_non_initial_version(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();
        let server = test_server(account_id)
            .with_version(4)
            .expect("non-negative version is valid");

        let result = repository.insert(account_id, server).await;

        assert_eq!(result, Err(RepositoryError::Conflict));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn rejects_insert_for_another_account(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let owner = AccountId::new();
        let different_account = AccountId::new();
        let server = test_server(owner);

        let result = repository.insert(different_account, server).await;

        assert_eq!(result, Err(RepositoryError::Conflict));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn concurrent_updates_allow_only_one_writer(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();
        let server = test_server(account_id);

        repository
            .insert(account_id, server.clone())
            .await
            .expect("server should be inserted");

        let mut first_copy = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");
        let mut second_copy = first_copy.clone();

        first_copy
            .transition_connection(ConnectionState::Reconnecting)
            .expect("offline server can reconnect");
        second_copy
            .transition_connection(ConnectionState::Error)
            .expect("offline server can enter error");

        let (first_result, second_result) = tokio::join!(
            repository.save(account_id, first_copy),
            repository.save(account_id, second_copy),
        );

        let successful_writes = [first_result.is_ok(), second_result.is_ok()]
            .into_iter()
            .filter(|success| *success)
            .count();
        assert_eq!(successful_writes, 1);

        let failed_result = if first_result.is_err() {
            first_result
        } else {
            second_result
        };
        assert_eq!(failed_result, Err(RepositoryError::Conflict));

        let persisted = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should still exist");

        assert_eq!(persisted.version(), 1);
        assert!(matches!(
            persisted.connection_state(),
            ConnectionState::Reconnecting | ConnectionState::Error
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn rejects_stale_aggregate_versions(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();
        let server = test_server(account_id);

        repository
            .insert(account_id, server.clone())
            .await
            .expect("server should be inserted");

        let mut first_copy = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");
        let stale_copy = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");

        first_copy
            .transition_connection(ConnectionState::Reconnecting)
            .expect("offline server can reconnect");

        let saved = repository
            .save(account_id, first_copy)
            .await
            .expect("first update should succeed");
        assert_eq!(saved.version(), 1);

        let stale_result = repository.save(account_id, stale_copy).await;
        assert_eq!(stale_result, Err(RepositoryError::Conflict));
    }
}

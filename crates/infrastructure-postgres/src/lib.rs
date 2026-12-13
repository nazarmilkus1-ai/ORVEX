//! PostgreSQL adapters for ORVEX application ports.

pub mod inbox;

use async_trait::async_trait;
use orvex_application::{RepositoryError, ServerRepository};
use orvex_domain::{AccountId, ConnectionState, Server, ServerId, ServerName};
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

/// A durable event waiting to be delivered to an external consumer.
#[derive(Clone, Debug, PartialEq, FromRow)]
pub struct OutboxMessage {
    pub id: Uuid,
    pub aggregate_id: Uuid,
    pub event_type: String,
    pub payload: sqlx::types::Json<serde_json::Value>,
    pub attempts: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub available_at: chrono::DateTime<chrono::Utc>,
    pub locked_by: Option<String>,
    pub lock_token: Option<Uuid>,
    pub locked_until: Option<chrono::DateTime<chrono::Utc>>,
}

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

    /// Creates a pool with an explicit connection-acquisition timeout.
    ///
    /// # Errors
    ///
    /// Returns an error when PostgreSQL cannot be reached or the pool cannot be created.
    pub async fn connect_with_timeout(
        database_url: &str,
        max_connections: u32,
        acquire_timeout: std::time::Duration,
    ) -> Result<Self, sqlx::Error> {
        if max_connections == 0 || acquire_timeout.is_zero() {
            return Err(sqlx::Error::Configuration(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "pool size and acquire timeout must be positive",
            ))));
        }

        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .acquire_timeout(acquire_timeout)
            .connect(database_url)
            .await?;

        Ok(Self { pool })
    }

    /// Returns a cloneable handle to the shared PostgreSQL connection pool.
    #[must_use]
    pub const fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Checks whether PostgreSQL can execute a lightweight query.
    ///
    /// # Errors
    ///
    /// Returns an error when the database is unavailable.
    pub async fn ping(&self) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    /// Closes the connection pool and waits for active connections to finish.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Applies all embedded database migrations.
    ///
    /// # Errors
    ///
    /// Returns an error when a migration fails.
    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!("./migrations").run(&self.pool).await
    }

    /// Saves a server update and its outbox event in one database transaction.
    ///
    /// The server change is rolled back if the event cannot be inserted.
    ///
    /// # Errors
    ///
    /// Returns `Conflict` for invalid input or stale state, and `Unavailable` for database failures.
    pub async fn save_server_with_outbox_event(
        &self,
        account_id: AccountId,
        server: Server,
        event_id: Uuid,
        event_type: &str,
        payload: serde_json::Value,
    ) -> Result<Server, RepositoryError> {
        if server.account_id() != account_id
            || event_type.trim().is_empty()
            || event_type.len() > 128
        {
            return Err(RepositoryError::Conflict);
        }

        let server_id = server.id().0;
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|_| RepositoryError::Unavailable)?;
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
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|_| RepositoryError::Unavailable)?
        .ok_or(RepositoryError::Conflict)?;

        let persisted = server
            .with_version(new_version)
            .map_err(|_| RepositoryError::Unavailable)?;

        let event_result = sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(event_id)
        .bind(server_id)
        .bind(event_type)
        .bind(sqlx::types::Json(payload))
        .execute(&mut *transaction)
        .await;

        match event_result {
            Ok(_) => {}
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                return Err(RepositoryError::Conflict);
            }
            Err(_) => return Err(RepositoryError::Unavailable),
        }

        transaction
            .commit()
            .await
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(persisted)
    }

    /// Inserts an event into the durable outbox.
    ///
    /// Returns `true` when inserted and `false` when the event ID already exists.
    ///
    /// # Errors
    ///
    /// Returns `Conflict` for an invalid event type and `Unavailable` for database failures.
    pub async fn enqueue_outbox_event(
        &self,
        id: Uuid,
        aggregate_id: Uuid,
        event_type: &str,
        payload: serde_json::Value,
    ) -> Result<bool, RepositoryError> {
        if event_type.trim().is_empty() || event_type.len() > 128 {
            return Err(RepositoryError::Conflict);
        }

        let result = sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(aggregate_id)
        .bind(event_type)
        .bind(sqlx::types::Json(payload))
        .execute(&self.pool)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        Ok(result.rows_affected() == 1)
    }

    /// Claims a bounded batch of available events using a time-limited worker lease.
    ///
    /// # Errors
    ///
    /// Returns `Conflict` for invalid lease parameters and `Unavailable` for database failures.
    pub async fn claim_outbox_events(
        &self,
        worker_id: &str,
        limit: i64,
        lease_seconds: i64,
    ) -> Result<Vec<OutboxMessage>, RepositoryError> {
        if worker_id.trim().is_empty()
            || worker_id.len() > 128
            || !(1..=100).contains(&limit)
            || !(1..=3600).contains(&lease_seconds)
        {
            return Err(RepositoryError::Conflict);
        }

        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|_| RepositoryError::Unavailable)?;
        let messages = sqlx::query_as::<_, OutboxMessage>(
            "WITH candidates AS (
                SELECT id
                FROM outbox_events
                WHERE published_at IS NULL
                  AND available_at <= NOW()
                  AND (locked_until IS NULL OR locked_until <= NOW())
                ORDER BY created_at, id
                FOR UPDATE SKIP LOCKED
                LIMIT $1
             )
             UPDATE outbox_events AS events
             SET locked_by = $2,
                 lock_token = gen_random_uuid(),
                 locked_until = NOW() + ($3 * INTERVAL '1 second'),
                 attempts = events.attempts + 1
             FROM candidates
             WHERE events.id = candidates.id
             RETURNING events.id, events.aggregate_id, events.event_type, events.payload,
                       events.attempts, events.created_at, events.available_at,
                       events.locked_by, events.lock_token, events.locked_until",
        )
        .bind(limit)
        .bind(worker_id)
        .bind(lease_seconds)
        .fetch_all(&mut *transaction)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        transaction
            .commit()
            .await
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(messages)
    }

    /// Claims only outbox events whose type is in the supplied allowlist.
    ///
    /// # Errors
    ///
    /// Returns `Conflict` for invalid bounds or event types and `Unavailable` for database failures.
    pub async fn claim_outbox_events_for_types(
        &self,
        worker_id: &str,
        limit: i64,
        lease_seconds: i64,
        event_types: &[String],
    ) -> Result<Vec<OutboxMessage>, RepositoryError> {
        if worker_id.trim().is_empty()
            || worker_id.len() > 128
            || !(1..=100).contains(&limit)
            || !(1..=3600).contains(&lease_seconds)
            || event_types.is_empty()
            || event_types.len() > 32
            || event_types
                .iter()
                .any(|value| value.trim().is_empty() || value.len() > 128)
        {
            return Err(RepositoryError::Conflict);
        }

        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|_| RepositoryError::Unavailable)?;
        let messages = sqlx::query_as::<_, OutboxMessage>(
            "WITH candidates AS (
                SELECT id
                FROM outbox_events
                WHERE published_at IS NULL
                  AND available_at <= NOW()
                  AND (locked_until IS NULL OR locked_until <= NOW())
                  AND event_type = ANY($4::text[])
                ORDER BY created_at, id
                FOR UPDATE SKIP LOCKED
                LIMIT $1
             )
             UPDATE outbox_events AS events
             SET locked_by = $2,
                 lock_token = gen_random_uuid(),
                 locked_until = NOW() + ($3 * INTERVAL '1 second'),
                 attempts = events.attempts + 1
             FROM candidates
             WHERE events.id = candidates.id
             RETURNING events.id, events.aggregate_id, events.event_type, events.payload,
                       events.attempts, events.created_at, events.available_at,
                       events.locked_by, events.lock_token, events.locked_until",
        )
        .bind(limit)
        .bind(worker_id)
        .bind(lease_seconds)
        .bind(event_types)
        .fetch_all(&mut *transaction)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        transaction
            .commit()
            .await
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(messages)
    }

    /// Marks an event as delivered only for the worker holding its active lease.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the database operation fails.
    pub async fn mark_outbox_event_published(
        &self,
        event_id: Uuid,
        lock_token: Uuid,
    ) -> Result<bool, RepositoryError> {
        let result = sqlx::query(
            "UPDATE outbox_events
             SET published_at = NOW(),
                 payload = CASE
                     WHEN event_type LIKE 'identity.%' THEN '{}'::jsonb
                     ELSE payload
                 END,
                 locked_by = NULL, lock_token = NULL,
                 locked_until = NULL, last_error = NULL
             WHERE id = $1 AND published_at IS NULL
               AND lock_token = $2 AND locked_until > NOW()",
        )
        .bind(event_id)
        .bind(lock_token)
        .execute(&self.pool)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        Ok(result.rows_affected() == 1)
    }

    /// Extends an active event lease without changing its fencing token.
    ///
    /// # Errors
    ///
    /// Returns `Conflict` for an invalid extension and `Unavailable` for database failures.
    pub async fn extend_outbox_lease(
        &self,
        event_id: Uuid,
        lock_token: Uuid,
        extension_seconds: i64,
    ) -> Result<bool, RepositoryError> {
        if !(5..=3600).contains(&extension_seconds) {
            return Err(RepositoryError::Conflict);
        }

        let result = sqlx::query(
            "UPDATE outbox_events
             SET locked_until = NOW() + ($3 * INTERVAL '1 second')
             WHERE id = $1 AND published_at IS NULL
               AND lock_token = $2 AND locked_until > NOW()",
        )
        .bind(event_id)
        .bind(lock_token)
        .bind(extension_seconds)
        .execute(&self.pool)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        Ok(result.rows_affected() == 1)
    }

    /// Releases a failed event and schedules its next delivery attempt.
    ///
    /// # Errors
    ///
    /// Returns `Conflict` for invalid retry data and `Unavailable` for database failures.
    pub async fn retry_outbox_event(
        &self,
        event_id: Uuid,
        lock_token: Uuid,
        retry_after_seconds: i64,
        error: &str,
    ) -> Result<bool, RepositoryError> {
        if !(0..=86_400).contains(&retry_after_seconds) || error.len() > 2_000 {
            return Err(RepositoryError::Conflict);
        }

        let result = sqlx::query(
            "UPDATE outbox_events
             SET available_at = NOW() + ($3 * INTERVAL '1 second'),
                 locked_by = NULL,
                 lock_token = NULL,
                 locked_until = NULL,
                 last_error = $4
             WHERE id = $1 AND published_at IS NULL
               AND lock_token = $2 AND locked_until > NOW()",
        )
        .bind(event_id)
        .bind(lock_token)
        .bind(retry_after_seconds)
        .bind(error)
        .execute(&self.pool)
        .await
        .map_err(|_| RepositoryError::Unavailable)?;

        Ok(result.rows_affected() == 1)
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
    async fn insert(&self, account_id: AccountId, server: Server) -> Result<(), RepositoryError> {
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
    async fn outbox_claims_are_exclusive_and_worker_scoped(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let event_id = Uuid::new_v4();
        let aggregate_id = Uuid::new_v4();

        assert!(
            repository
                .enqueue_outbox_event(
                    event_id,
                    aggregate_id,
                    "server.command.requested",
                    serde_json::json!({"command": "status"}),
                )
                .await
                .expect("outbox insert should succeed")
        );

        let first_claim = repository
            .claim_outbox_events("worker-a", 10, 60)
            .await
            .expect("worker should claim pending event");
        assert_eq!(first_claim.len(), 1);
        assert_eq!(first_claim[0].id, event_id);
        assert_eq!(first_claim[0].attempts, 1);

        let second_claim = repository
            .claim_outbox_events("worker-b", 10, 60)
            .await
            .expect("another worker should query pending events");
        assert_eq!(second_claim.len(), 0);

        assert!(
            !repository
                .mark_outbox_event_published(event_id, Uuid::nil())
                .await
                .expect("wrong worker acknowledgement should be rejected")
        );

        assert!(
            repository
                .retry_outbox_event(
                    event_id,
                    first_claim[0].lock_token.expect("claim has token"),
                    0,
                    "temporary delivery error",
                )
                .await
                .expect("worker should release failed event")
        );

        let retry_claim = repository
            .claim_outbox_events("worker-b", 10, 60)
            .await
            .expect("second worker should claim released event");
        assert_eq!(retry_claim.len(), 1);
        assert_eq!(retry_claim[0].attempts, 2);

        assert!(
            repository
                .mark_outbox_event_published(
                    event_id,
                    retry_claim[0].lock_token.expect("claim has token"),
                )
                .await
                .expect("lease owner should acknowledge delivery")
        );

        let completed_claim = repository
            .claim_outbox_events("worker-c", 10, 60)
            .await
            .expect("completed event should not be claimable");
        assert_eq!(completed_claim.len(), 0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn successful_identity_delivery_redacts_outbox_payload(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool.clone());
        let identity_event_id = Uuid::new_v4();
        let server_event_id = Uuid::new_v4();
        let aggregate_id = Uuid::new_v4();

        repository
            .enqueue_outbox_event(
                identity_event_id,
                aggregate_id,
                "identity.password_reset_requested",
                serde_json::json!({
                    "email": "user@example.com",
                    "reset_token": "sensitive-one-time-token"
                }),
            )
            .await
            .expect("identity event should be queued");
        repository
            .enqueue_outbox_event(
                server_event_id,
                aggregate_id,
                "server.state.changed",
                serde_json::json!({"state": "online"}),
            )
            .await
            .expect("server event should be queued");

        let claims = repository
            .claim_outbox_events("redaction-worker", 2, 60)
            .await
            .expect("worker should claim both events");
        assert_eq!(claims.len(), 2);

        for event in claims {
            repository
                .mark_outbox_event_published(
                    event.id,
                    event.lock_token.expect("claimed event has a lease token"),
                )
                .await
                .expect("delivery should be acknowledged");
        }

        let identity_payload = sqlx::query_scalar::<_, sqlx::types::Json<serde_json::Value>>(
            "SELECT payload FROM outbox_events WHERE id = $1",
        )
        .bind(identity_event_id)
        .fetch_one(&pool)
        .await
        .expect("identity payload should remain queryable");
        assert_eq!(identity_payload.0, serde_json::json!({}));

        let server_payload = sqlx::query_scalar::<_, sqlx::types::Json<serde_json::Value>>(
            "SELECT payload FROM outbox_events WHERE id = $1",
        )
        .bind(server_event_id)
        .fetch_one(&pool)
        .await
        .expect("server payload should remain queryable");
        assert_eq!(server_payload.0, serde_json::json!({"state": "online"}));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn lease_extension_requires_the_current_fencing_token(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool.clone());
        let event_id = Uuid::new_v4();
        repository
            .enqueue_outbox_event(
                event_id,
                Uuid::new_v4(),
                "server.state.changed",
                serde_json::json!({"state": "online"}),
            )
            .await
            .expect("event should be queued");

        let claim = repository
            .claim_outbox_events("lease-worker", 1, 30)
            .await
            .expect("worker should claim event");
        let token = claim[0].lock_token.expect("claim has token");
        let original_deadline = claim[0].locked_until.expect("claim has deadline");

        assert!(
            repository
                .extend_outbox_lease(event_id, token, 120)
                .await
                .expect("current lease should be extendable")
        );

        let extended_deadline = sqlx::query_scalar::<_, chrono::DateTime<chrono::Utc>>(
            "SELECT locked_until FROM outbox_events WHERE id = $1",
        )
        .bind(event_id)
        .fetch_one(&pool)
        .await
        .expect("extended deadline should be readable");
        assert!(extended_deadline > original_deadline);

        assert!(
            !repository
                .extend_outbox_lease(event_id, Uuid::new_v4(), 120)
                .await
                .expect("stale token should be rejected")
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn expired_lease_token_cannot_acknowledge_reclaimed_event(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool.clone());
        let event_id = Uuid::new_v4();

        repository
            .enqueue_outbox_event(
                event_id,
                Uuid::new_v4(),
                "server.state.changed",
                serde_json::json!({"state": "online"}),
            )
            .await
            .expect("event should be queued");

        let old_claim = repository
            .claim_outbox_events("same-worker", 1, 60)
            .await
            .expect("first claim should succeed");
        let old_token = old_claim[0].lock_token.expect("claim has token");

        sqlx::query(
            "UPDATE outbox_events SET locked_until = NOW() - INTERVAL '1 second' WHERE id = $1",
        )
        .bind(event_id)
        .execute(&pool)
        .await
        .expect("test should expire the first lease");

        let new_claim = repository
            .claim_outbox_events("same-worker", 1, 60)
            .await
            .expect("reclaim should succeed");
        let new_token = new_claim[0].lock_token.expect("reclaim has token");

        assert_ne!(old_token, new_token);
        assert!(
            !repository
                .mark_outbox_event_published(event_id, old_token)
                .await
                .expect("stale acknowledgement should be rejected")
        );
        assert!(
            repository
                .mark_outbox_event_published(event_id, new_token)
                .await
                .expect("current lease should acknowledge")
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn commits_server_update_and_outbox_event_together(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();
        let server = test_server(account_id);

        repository
            .insert(account_id, server.clone())
            .await
            .expect("server should be inserted");

        let mut update = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");
        update
            .transition_connection(ConnectionState::Reconnecting)
            .expect("offline server can reconnect");

        let saved = repository
            .save_server_with_outbox_event(
                account_id,
                update,
                Uuid::new_v4(),
                "server.state.changed",
                serde_json::json!({"state": "reconnecting"}),
            )
            .await
            .expect("server and event should commit together");

        assert_eq!(saved.version(), 1);
        assert_eq!(saved.connection_state(), ConnectionState::Reconnecting);

        let claimed = repository
            .claim_outbox_events("worker-atomic", 10, 60)
            .await
            .expect("committed event should be claimable");
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].aggregate_id, server.id().0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn server_update_and_outbox_event_commit_atomically(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let account_id = AccountId::new();
        let server = test_server(account_id);

        repository
            .insert(account_id, server.clone())
            .await
            .expect("server should be inserted");

        let mut update = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");
        update
            .transition_connection(ConnectionState::Reconnecting)
            .expect("offline server can reconnect");

        let event_id = Uuid::new_v4();
        repository
            .enqueue_outbox_event(
                event_id,
                server.id().0,
                "server.state.changed",
                serde_json::json!({"state": "existing"}),
            )
            .await
            .expect("event should be inserted");

        let result = repository
            .save_server_with_outbox_event(
                account_id,
                update,
                event_id,
                "server.state.changed",
                serde_json::json!({"state": "reconnecting"}),
            )
            .await;
        assert!(matches!(result, Err(RepositoryError::Conflict)));

        let unchanged = repository
            .find_by_id(account_id, server.id())
            .await
            .expect("repository should be available")
            .expect("server should exist");
        assert_eq!(unchanged.version(), 0);
        assert_eq!(unchanged.connection_state(), ConnectionState::Offline);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn outbox_enqueue_is_idempotent_by_event_id(pool: PgPool) {
        let repository = PostgresServerRepository::new(pool);
        let event_id = Uuid::new_v4();
        let aggregate_id = Uuid::new_v4();
        let payload = serde_json::json!({"state": "online"});

        assert!(
            repository
                .enqueue_outbox_event(
                    event_id,
                    aggregate_id,
                    "server.state.changed",
                    payload.clone(),
                )
                .await
                .expect("first insert should succeed")
        );
        assert!(
            !repository
                .enqueue_outbox_event(event_id, aggregate_id, "server.state.changed", payload)
                .await
                .expect("duplicate event should be ignored")
        );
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
                        server
                            .transition_connection(ConnectionState::Reconnecting)
                            .expect("offline can reconnect");
                    }
                    ConnectionState::Online => {
                        server
                            .transition_connection(ConnectionState::Online)
                            .expect("offline can become online");
                    }
                    ConnectionState::Error => {
                        server
                            .transition_connection(ConnectionState::Error)
                            .expect("offline can enter error");
                    }
                    ConnectionState::Stale => {
                        server
                            .transition_connection(ConnectionState::Reconnecting)
                            .expect("offline can reconnect");
                        server
                            .transition_connection(ConnectionState::Stale)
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

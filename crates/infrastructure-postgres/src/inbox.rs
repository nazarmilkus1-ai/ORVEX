//! Durable inbox storage for idempotent event consumption.
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, FromRow)]
pub struct InboxMessage {
    pub consumer_name: String,
    pub event_id: Uuid,
    pub aggregate_id: Uuid,
    pub event_type: String,
    pub payload: sqlx::types::Json<serde_json::Value>,
    pub received_at: DateTime<Utc>,
    pub available_at: DateTime<Utc>,
    pub attempts: i32,
    pub locked_by: Option<String>,
    pub lock_token: Option<Uuid>,
    pub locked_until: Option<DateTime<Utc>>,
    pub processed_at: Option<DateTime<Utc>>,
    pub dead_lettered_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

/// Metadata for a dead-letter event. Payloads are intentionally excluded.
#[derive(Clone, Debug, PartialEq, FromRow)]
pub struct DeadLetterSummary {
    pub consumer_name: String,
    pub event_id: Uuid,
    pub aggregate_id: Uuid,
    pub event_type: String,
    pub received_at: DateTime<Utc>,
    pub attempts: i32,
    pub dead_lettered_at: DateTime<Utc>,
    pub last_error: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InboxInsertResult {
    Inserted,
    Duplicate,
}

#[derive(Debug)]
pub enum InboxError {
    InvalidInput,
    IdempotencyConflict,
    Database(sqlx::Error),
}

impl std::fmt::Display for InboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput => f.write_str("invalid inbox input"),
            Self::IdempotencyConflict => f.write_str("event ID reused with different content"),
            Self::Database(_) => f.write_str("inbox database operation failed"),
        }
    }
}

impl std::error::Error for InboxError {}

impl From<sqlx::Error> for InboxError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

#[derive(Clone, Debug)]
pub struct PostgresInboxRepository {
    pool: PgPool,
}

impl PostgresInboxRepository {
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Durably accepts an event and deduplicates by consumer name and event ID.
    ///
    /// # Errors
    /// Returns `InvalidInput`, `IdempotencyConflict`, or `Database` on failure.
    pub async fn accept(
        &self,
        consumer_name: &str,
        event_id: Uuid,
        aggregate_id: Uuid,
        event_type: &str,
        payload: serde_json::Value,
    ) -> Result<InboxInsertResult, InboxError> {
        if consumer_name.trim().is_empty()
            || consumer_name.len() > 128
            || event_type.trim().is_empty()
            || event_type.len() > 128
        {
            return Err(InboxError::InvalidInput);
        }

        let inserted = sqlx::query(
            "INSERT INTO inbox_events (consumer_name, event_id, aggregate_id, event_type, payload)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (consumer_name, event_id) DO NOTHING",
        )
        .bind(consumer_name)
        .bind(event_id)
        .bind(aggregate_id)
        .bind(event_type)
        .bind(sqlx::types::Json(payload.clone()))
        .execute(&self.pool)
        .await?;

        if inserted.rows_affected() == 1 {
            return Ok(InboxInsertResult::Inserted);
        }

        let existing = sqlx::query_as::<_, InboxMessage>(
            "SELECT consumer_name, event_id, aggregate_id, event_type, payload, received_at,
                    available_at, attempts, locked_by, lock_token, locked_until, processed_at, dead_lettered_at, last_error
             FROM inbox_events WHERE consumer_name = $1 AND event_id = $2",
        )
        .bind(consumer_name)
        .bind(event_id)
        .fetch_one(&self.pool)
        .await?;

        if existing.aggregate_id != aggregate_id
            || existing.event_type != event_type
            || existing.payload.0 != payload
        {
            return Err(InboxError::IdempotencyConflict);
        }

        Ok(InboxInsertResult::Duplicate)
    }

    /// Claims pending events for a consumer with unique fencing tokens.
    ///
    /// # Errors
    /// Returns `InvalidInput` for invalid parameters or `Database` on PostgreSQL failure.
    pub async fn claim(
        &self,
        consumer_name: &str,
        worker_id: &str,
        limit: i64,
        lease_seconds: i64,
    ) -> Result<Vec<InboxMessage>, InboxError> {
        if consumer_name.trim().is_empty()
            || consumer_name.len() > 128
            || worker_id.trim().is_empty()
            || worker_id.len() > 128
            || !(1..=100).contains(&limit)
            || !(1..=3600).contains(&lease_seconds)
        {
            return Err(InboxError::InvalidInput);
        }

        let mut tx = self.pool.begin().await?;
        let rows = sqlx::query_as::<_, InboxMessage>(
            "WITH candidates AS (
                SELECT consumer_name, event_id FROM inbox_events
                WHERE consumer_name = $1 AND processed_at IS NULL AND dead_lettered_at IS NULL
                  AND available_at <= NOW()
                  AND (locked_until IS NULL OR locked_until <= NOW())
                ORDER BY received_at, event_id FOR UPDATE SKIP LOCKED LIMIT $2
             )
             UPDATE inbox_events AS e
             SET locked_by = $3, lock_token = gen_random_uuid(),
                 locked_until = NOW() + ($4 * INTERVAL '1 second'),
                 attempts = e.attempts + 1
             FROM candidates c
             WHERE e.consumer_name = c.consumer_name AND e.event_id = c.event_id
             RETURNING e.consumer_name, e.event_id, e.aggregate_id, e.event_type, e.payload,
                       e.received_at, e.available_at, e.attempts, e.locked_by, e.lock_token,
                       e.locked_until, e.processed_at, e.dead_lettered_at, e.last_error",
        )
        .bind(consumer_name)
        .bind(limit)
        .bind(worker_id)
        .bind(lease_seconds)
        .fetch_all(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(rows)
    }

    /// Marks an event processed only for its current active lease owner.
    ///
    /// # Errors
    /// Returns `Database` when PostgreSQL rejects the operation.
    pub async fn mark_processed(
        &self,
        consumer: &str,
        event_id: Uuid,
        token: Uuid,
    ) -> Result<bool, InboxError> {
        let result = sqlx::query(
            "UPDATE inbox_events SET processed_at = NOW(), locked_by = NULL,
                    lock_token = NULL, locked_until = NULL, last_error = NULL
             WHERE consumer_name = $1 AND event_id = $2 AND processed_at IS NULL
               AND lock_token = $3 AND locked_until > NOW()",
        )
        .bind(consumer)
        .bind(event_id)
        .bind(token)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Permanently moves a failed event out of the pending queue.
    ///
    /// # Errors
    /// Returns `InvalidInput` for an invalid diagnostic or `Database` on PostgreSQL failure.
    pub async fn dead_letter(
        &self,
        consumer: &str,
        event_id: Uuid,
        token: Uuid,
        error: &str,
    ) -> Result<bool, InboxError> {
        if error.is_empty() || error.len() > 2_000 {
            return Err(InboxError::InvalidInput);
        }

        let result = sqlx::query(
            "UPDATE inbox_events SET dead_lettered_at = NOW(), last_error = $4,
                    locked_by = NULL, lock_token = NULL, locked_until = NULL
             WHERE consumer_name = $1 AND event_id = $2 AND processed_at IS NULL
               AND dead_lettered_at IS NULL AND lock_token = $3 AND locked_until > NOW()",
        )
        .bind(consumer)
        .bind(event_id)
        .bind(token)
        .bind(error)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Lists dead-letter metadata for one consumer, newest first.
    ///
    /// Payloads are deliberately omitted because event data may contain sensitive values.
    /// The cursor is the (`dead_lettered_at`, `event_id`) pair from the last returned row.
    ///
    /// # Errors
    /// Returns `InvalidInput` for invalid filters or `Database` on PostgreSQL failure.
    pub async fn list_dead_letters(
        &self,
        consumer: &str,
        limit: i64,
        before: Option<(DateTime<Utc>, Uuid)>,
    ) -> Result<Vec<DeadLetterSummary>, InboxError> {
        if consumer.trim().is_empty() || consumer.len() > 128 || !(1..=100).contains(&limit) {
            return Err(InboxError::InvalidInput);
        }

        let (before_at, before_id) = match before {
            Some((timestamp, event_id)) => (Some(timestamp), Some(event_id)),
            None => (None, None),
        };

        sqlx::query_as::<_, DeadLetterSummary>(
            "SELECT consumer_name, event_id, aggregate_id, event_type, received_at,
                    attempts, dead_lettered_at, last_error
             FROM inbox_events
             WHERE consumer_name = $1 AND dead_lettered_at IS NOT NULL
               AND processed_at IS NULL
               AND ($2::timestamptz IS NULL OR (dead_lettered_at, event_id) < ($2, $3))
             ORDER BY dead_lettered_at DESC, event_id DESC
             LIMIT $4",
        )
        .bind(consumer)
        .bind(before_at)
        .bind(before_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Requeues a dead-letter event and records the operator action atomically.
    ///
    /// The caller must authenticate `actor_id` and authorize the operation before
    /// calling this infrastructure method. This method is not an authorization boundary.
    /// A successful replay resets the delivery-attempt budget and preserves the event ID.
    ///
    /// # Errors
    /// Returns `InvalidInput` for invalid identity/reason data or `Database` on failure.
    pub async fn replay_dead_letter(
        &self,
        consumer: &str,
        event_id: Uuid,
        actor_id: Uuid,
        reason: &str,
    ) -> Result<bool, InboxError> {
        if consumer.trim().is_empty()
            || consumer.len() > 128
            || actor_id.is_nil()
            || reason.trim().is_empty()
            || reason.len() > 1_000
        {
            return Err(InboxError::InvalidInput);
        }

        let mut tx = self.pool.begin().await?;
        let previous_attempts = sqlx::query_scalar::<_, i32>(
            "SELECT attempts FROM inbox_events
             WHERE consumer_name = $1 AND event_id = $2
               AND processed_at IS NULL AND dead_lettered_at IS NOT NULL
             FOR UPDATE",
        )
        .bind(consumer)
        .bind(event_id)
        .fetch_optional(&mut *tx)
        .await?;

        let Some(previous_attempts) = previous_attempts else {
            tx.rollback().await?;
            return Ok(false);
        };

        sqlx::query(
            "UPDATE inbox_events
             SET dead_lettered_at = NULL, attempts = 0, available_at = NOW(), last_error = NULL
             WHERE consumer_name = $1 AND event_id = $2 AND processed_at IS NULL
               AND dead_lettered_at IS NOT NULL",
        )
        .bind(consumer)
        .bind(event_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO inbox_dead_letter_replays
                (consumer_name, event_id, actor_id, reason, previous_attempts)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(consumer)
        .bind(event_id)
        .bind(actor_id)
        .bind(reason.trim())
        .bind(previous_attempts)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(true)
    }

    /// Extends an active lease without changing its fencing token.
    ///
    /// # Errors
    /// Returns `InvalidInput` for an invalid duration or `Database` on PostgreSQL failure.
    pub async fn extend_lease(
        &self,
        consumer: &str,
        event_id: Uuid,
        token: Uuid,
        seconds: i64,
    ) -> Result<bool, InboxError> {
        if !(5..=3600).contains(&seconds) {
            return Err(InboxError::InvalidInput);
        }

        let result = sqlx::query(
            "UPDATE inbox_events SET locked_until = NOW() + ($4 * INTERVAL '1 second')
             WHERE consumer_name = $1 AND event_id = $2 AND processed_at IS NULL
               AND lock_token = $3 AND locked_until > NOW()",
        )
        .bind(consumer)
        .bind(event_id)
        .bind(token)
        .bind(seconds)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Releases a failed event and schedules its next attempt.
    ///
    /// # Errors
    /// Returns `InvalidInput` for invalid retry data or `Database` on PostgreSQL failure.
    pub async fn retry(
        &self,
        consumer: &str,
        event_id: Uuid,
        token: Uuid,
        retry_seconds: i64,
        error: &str,
    ) -> Result<bool, InboxError> {
        if !(0..=86_400).contains(&retry_seconds) || error.len() > 2_000 {
            return Err(InboxError::InvalidInput);
        }

        let result = sqlx::query(
            "UPDATE inbox_events SET available_at = NOW() + ($4 * INTERVAL '1 second'),
                    locked_by = NULL, lock_token = NULL, locked_until = NULL, last_error = $5
             WHERE consumer_name = $1 AND event_id = $2 AND processed_at IS NULL
               AND lock_token = $3 AND locked_until > NOW()",
        )
        .bind(consumer)
        .bind(event_id)
        .bind(token)
        .bind(retry_seconds)
        .bind(error)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
    }
}

#[async_trait::async_trait]
impl orvex_application::dead_letters::DeadLetterRepository for PostgresInboxRepository {
    async fn list_for_server(
        &self,
        server_id: orvex_domain::ServerId,
        consumer: &str,
        limit: i64,
        before: Option<orvex_application::dead_letters::DeadLetterCursor>,
    ) -> Result<
        Vec<orvex_application::dead_letters::DeadLetterRecord>,
        orvex_application::dead_letters::DeadLetterRepositoryError,
    > {
        if consumer.trim().is_empty() || consumer.len() > 128 || !(1..=100).contains(&limit) {
            return Err(orvex_application::dead_letters::DeadLetterRepositoryError::InvalidInput);
        }

        let (before_at, before_id) = match before {
            Some(cursor) => (Some(cursor.dead_lettered_at), Some(cursor.event_id)),
            None => (None, None),
        };

        let rows = sqlx::query_as::<_, DeadLetterSummary>(
            "SELECT consumer_name, event_id, aggregate_id, event_type, received_at,
                    attempts, dead_lettered_at, last_error
             FROM inbox_events
             WHERE aggregate_id = $1 AND consumer_name = $2
               AND dead_lettered_at IS NOT NULL AND processed_at IS NULL
               AND ($3::timestamptz IS NULL OR (dead_lettered_at, event_id) < ($3, $4))
             ORDER BY dead_lettered_at DESC, event_id DESC
             LIMIT $5",
        )
        .bind(server_id.0)
        .bind(consumer)
        .bind(before_at)
        .bind(before_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable)?;

        Ok(rows
            .into_iter()
            .map(|row| orvex_application::dead_letters::DeadLetterRecord {
                consumer_name: row.consumer_name,
                event_id: row.event_id,
                aggregate_id: row.aggregate_id,
                event_type: row.event_type,
                received_at: row.received_at,
                attempts: row.attempts,
                dead_lettered_at: row.dead_lettered_at,
                last_error: row.last_error,
            })
            .collect())
    }

    async fn replay_for_server(
        &self,
        server_id: orvex_domain::ServerId,
        consumer: &str,
        event_id: Uuid,
        actor_id: Uuid,
        reason: &str,
    ) -> Result<bool, orvex_application::dead_letters::DeadLetterRepositoryError> {
        if consumer.trim().is_empty()
            || consumer.len() > 128
            || event_id.is_nil()
            || actor_id.is_nil()
            || reason.trim().is_empty()
            || reason.len() > 1_000
        {
            return Err(orvex_application::dead_letters::DeadLetterRepositoryError::InvalidInput);
        }

        let mut tx =
            self.pool.begin().await.map_err(|_| {
                orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable
            })?;

        let previous_attempts = sqlx::query_scalar::<_, i32>(
            "SELECT attempts FROM inbox_events
             WHERE aggregate_id = $1 AND consumer_name = $2 AND event_id = $3
               AND processed_at IS NULL AND dead_lettered_at IS NOT NULL
             FOR UPDATE",
        )
        .bind(server_id.0)
        .bind(consumer)
        .bind(event_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable)?;

        let Some(previous_attempts) = previous_attempts else {
            tx.rollback().await.map_err(|_| {
                orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable
            })?;
            return Ok(false);
        };

        sqlx::query(
            "UPDATE inbox_events
             SET dead_lettered_at = NULL, attempts = 0, available_at = NOW(), last_error = NULL
             WHERE aggregate_id = $1 AND consumer_name = $2 AND event_id = $3
               AND processed_at IS NULL AND dead_lettered_at IS NOT NULL",
        )
        .bind(server_id.0)
        .bind(consumer)
        .bind(event_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable)?;

        sqlx::query(
            "INSERT INTO inbox_dead_letter_replays
                (consumer_name, event_id, actor_id, reason, previous_attempts)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(consumer)
        .bind(event_id)
        .bind(actor_id)
        .bind(reason.trim())
        .bind(previous_attempts)
        .execute(&mut *tx)
        .await
        .map_err(|_| orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable)?;

        tx.commit()
            .await
            .map_err(|_| orvex_application::dead_letters::DeadLetterRepositoryError::Unavailable)?;
        Ok(true)
    }
}

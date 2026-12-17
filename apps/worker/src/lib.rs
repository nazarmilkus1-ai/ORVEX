//! Reliable processing loops for ORVEX durable events.

pub mod inbox;

use async_trait::async_trait;
use orvex_infrastructure_postgres::{OutboxMessage, PostgresServerRepository};
use std::time::Duration;
use tokio::time::{MissedTickBehavior, interval, sleep};

/// Publishes one event to its configured destination.
///
/// The outbox worker provides at-least-once delivery. A publisher may receive
/// the same event more than once when delivery succeeds but acknowledgement is
/// lost, the lease expires, or the delivery timeout is reached. Publishers
/// should use the event ID for destination-side deduplication when supported.
#[async_trait]
pub trait EventPublisher: Send + Sync {
    /// Publishes an event. The same event ID may be published more than once.
    async fn publish(&self, event: &OutboxMessage) -> Result<(), PublishError>;
}

/// A delivery failure that should be retried.
#[derive(Debug)]
pub struct PublishError {
    message: String,
}

impl PublishError {
    /// Creates a delivery error with a safe diagnostic message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Returns the diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Result counters for one claimed batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchReport {
    pub claimed: usize,
    pub published: usize,
    pub retried: usize,
    pub lease_lost: usize,
}

/// Processes durable outbox events using bounded leases and retry scheduling.
///
/// Delivery is at-least-once, not exactly-once. A timeout or lost acknowledgement
/// can cause a destination to receive an event again on a later attempt.
pub struct OutboxWorker<P> {
    repository: PostgresServerRepository,
    publisher: P,
    worker_id: String,
    batch_size: i64,
    lease_seconds: i64,
    delivery_timeout: Duration,
    event_types: Option<Vec<String>>,
}

impl<P> OutboxWorker<P>
where
    P: EventPublisher,
{
    /// Creates a worker with validated polling and lease settings.
    ///
    /// # Errors
    ///
    /// Returns an error when the worker ID or numeric settings are invalid.
    pub fn new(
        repository: PostgresServerRepository,
        publisher: P,
        worker_id: String,
        batch_size: i64,
        lease_seconds: i64,
    ) -> Result<Self, &'static str> {
        if worker_id.trim().is_empty() || worker_id.len() > 128 {
            return Err("worker ID must contain 1 to 128 non-whitespace bytes");
        }
        if !(1..=100).contains(&batch_size) {
            return Err("batch size must be between 1 and 100");
        }
        if !(5..=3600).contains(&lease_seconds) {
            return Err("lease duration must be between 5 and 3600 seconds");
        }

        Ok(Self {
            repository,
            publisher,
            worker_id,
            batch_size,
            lease_seconds,
            delivery_timeout: Duration::from_secs(300),
            event_types: None,
        })
    }

    /// Overrides the maximum duration of one publish attempt.
    ///
    /// # Errors
    ///
    /// Returns an error when the timeout is zero or exceeds one hour.
    pub fn with_delivery_timeout(mut self, timeout: Duration) -> Result<Self, &'static str> {
        if timeout.is_zero() || timeout > Duration::from_secs(3_600) {
            return Err("delivery timeout must be greater than zero and at most one hour");
        }
        self.delivery_timeout = timeout;
        Ok(self)
    }

    /// Restricts this worker to an explicit allowlist of outbox event types.
    ///
    /// # Errors
    ///
    /// Returns an error when the allowlist is empty, too large, duplicated, or contains invalid values.
    pub fn with_event_types(mut self, event_types: Vec<String>) -> Result<Self, &'static str> {
        if event_types.is_empty() || event_types.len() > 32 {
            return Err("event type allowlist must contain between 1 and 32 entries");
        }
        let unique = event_types.iter().collect::<std::collections::HashSet<_>>();
        if unique.len() != event_types.len()
            || event_types
                .iter()
                .any(|value| value.trim().is_empty() || value.len() > 128)
        {
            return Err("event type allowlist contains invalid or duplicate values");
        }
        self.event_types = Some(event_types);
        Ok(self)
    }

    /// Claims and processes one bounded batch.
    ///
    /// # Errors
    ///
    /// Returns an error when PostgreSQL cannot claim, acknowledge, or reschedule events.
    pub async fn process_batch(&self) -> Result<BatchReport, WorkerRepositoryError> {
        let mut report = BatchReport::default();

        // Claim one event at a time so queued events do not lose their leases
        // while this worker is processing an earlier event in the batch.
        for _ in 0..self.batch_size {
            let mut events = if let Some(event_types) = &self.event_types {
                self.repository
                    .claim_outbox_events_for_types(
                        &self.worker_id,
                        1,
                        self.lease_seconds,
                        event_types,
                    )
                    .await
            } else {
                self.repository
                    .claim_outbox_events(&self.worker_id, 1, self.lease_seconds)
                    .await
            }
            .map_err(WorkerRepositoryError::from)?;
            let Some(event) = events.pop() else {
                break;
            };
            report.claimed += 1;
            let event_id = event.id;
            let lease_token = event
                .lock_token
                .ok_or(WorkerRepositoryError::InvalidLease)?;

            let publish_attempt = self.publish_with_lease_renewal(&event, lease_token).await?;

            let publish_result = match publish_attempt {
                PublishAttempt::Completed(result) => result,
                PublishAttempt::LeaseLost => {
                    report.lease_lost += 1;
                    tracing::warn!(%event_id, "outbox lease lost while publishing; result left unacknowledged");
                    continue;
                }
            };

            match publish_result {
                Ok(()) => {
                    if self
                        .repository
                        .mark_outbox_event_published(event_id, lease_token)
                        .await
                        .map_err(WorkerRepositoryError::from)?
                    {
                        report.published += 1;
                    } else {
                        report.lease_lost += 1;
                        tracing::warn!(%event_id, "outbox lease expired before acknowledgement");
                    }
                }
                Err(error) => {
                    let delay = retry_delay_seconds(event.attempts);
                    let message = truncate_error(error.message());
                    if self
                        .repository
                        .retry_outbox_event(event_id, lease_token, delay, &message)
                        .await
                        .map_err(WorkerRepositoryError::from)?
                    {
                        report.retried += 1;
                        tracing::warn!(%event_id, delay, "outbox delivery failed; retry scheduled");
                    } else {
                        report.lease_lost += 1;
                        tracing::warn!(%event_id, "outbox lease expired before retry could be scheduled");
                    }
                }
            }
        }

        Ok(report)
    }

    async fn publish_with_lease_renewal(
        &self,
        event: &OutboxMessage,
        lock_token: uuid::Uuid,
    ) -> Result<PublishAttempt, WorkerRepositoryError> {
        let mut renewal = interval(Duration::from_secs(
            u64::try_from((self.lease_seconds / 3).max(1)).unwrap_or(1),
        ));
        renewal.set_missed_tick_behavior(MissedTickBehavior::Delay);
        renewal.tick().await;

        let delivery_deadline = sleep(self.delivery_timeout);
        tokio::pin!(delivery_deadline);
        let publish = self.publisher.publish(event);
        tokio::pin!(publish);

        loop {
            tokio::select! {
                result = &mut publish => return Ok(PublishAttempt::Completed(result)),
                _ = renewal.tick() => {
                    let extended = self.repository
                        .extend_outbox_lease(event.id, lock_token, self.lease_seconds)
                        .await
                        .map_err(WorkerRepositoryError::from)?;
                    if !extended {
                        return Ok(PublishAttempt::LeaseLost);
                    }
                }
                () = &mut delivery_deadline => {
                    return Ok(PublishAttempt::Completed(Err(PublishError::new(
                        "delivery exceeded its configured timeout",
                    ))));
                }
            }
        }
    }
}

enum PublishAttempt {
    Completed(Result<(), PublishError>),
    LeaseLost,
}

/// Computes capped exponential backoff from the current delivery attempt.
#[must_use]
pub fn retry_delay_seconds(attempts: i32) -> i64 {
    let bounded_attempts = attempts.clamp(0, 12);
    let exponent = match bounded_attempts {
        0 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        6 => 6,
        7 => 7,
        8 => 8,
        9 => 9,
        10 => 10,
        11 => 11,
        _ => 12,
    };
    let delay = 1_i64 << exponent;
    if delay > 3600 { 3600 } else { delay }
}

fn truncate_error(message: &str) -> String {
    message.chars().take(2_000).collect()
}

/// Converts a repository error into a worker-level failure.
pub mod repository_error {
    use orvex_application::RepositoryError;

    /// Error returned by the repository while processing an outbox batch.
    #[derive(Debug)]
    pub enum WorkerRepositoryError {
        /// The database operation failed.
        Repository(RepositoryError),
        /// A claimed event did not contain a lease token.
        InvalidLease,
    }

    impl From<RepositoryError> for WorkerRepositoryError {
        fn from(value: RepositoryError) -> Self {
            Self::Repository(value)
        }
    }
}

pub use repository_error::WorkerRepositoryError;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_delay_is_exponential_and_capped() {
        assert_eq!(retry_delay_seconds(1), 2);
        assert_eq!(retry_delay_seconds(2), 4);
        assert_eq!(retry_delay_seconds(10), 1_024);
        assert_eq!(retry_delay_seconds(20), 3_600);
        assert_eq!(retry_delay_seconds(0), 1);
    }

    #[test]
    fn retry_delay_never_exceeds_one_hour() {
        assert_eq!(retry_delay_seconds(100), 3_600);
    }

    #[test]
    fn error_message_is_truncated_by_character_count() {
        let long = "x".repeat(2_500);
        assert_eq!(truncate_error(&long).len(), 2_000);
    }
}

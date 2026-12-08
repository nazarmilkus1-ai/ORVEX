//! Reliable processing loop for durable ORVEX inbox events.

use std::{collections::HashMap, sync::Arc, time::Duration};

use orvex_application::{EventConsumer, EventHandlingError, IncomingEvent};
use orvex_infrastructure_postgres::inbox::{InboxMessage, PostgresInboxRepository};
use tokio::time::{MissedTickBehavior, interval, sleep};
use uuid::Uuid;

/// Result counters for one inbox processing batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InboxBatchReport {
    pub claimed: usize,
    pub processed: usize,
    pub retried: usize,
    pub dead_lettered: usize,
    pub lease_lost: usize,
    pub unhandled: usize,
}

/// Processes durable inbox events using registered application consumers.
pub struct InboxDispatcher {
    repository: PostgresInboxRepository,
    consumer_name: String,
    worker_id: String,
    handlers: HashMap<String, Arc<dyn EventConsumer>>,
    batch_size: i64,
    lease_seconds: i64,
    processing_timeout: Duration,
    max_attempts: i32,
}

impl InboxDispatcher {
    /// Creates a dispatcher with explicit event handlers and bounded settings.
    ///
    /// # Errors
    ///
    /// Returns an error when identifiers or numeric settings are invalid,
    /// or when no handlers are registered.
    pub fn new(
        repository: PostgresInboxRepository,
        consumer_name: String,
        worker_id: String,
        handlers: HashMap<String, Arc<dyn EventConsumer>>,
        batch_size: i64,
        lease_seconds: i64,
    ) -> Result<Self, &'static str> {
        if consumer_name.trim().is_empty() || consumer_name.len() > 128 {
            return Err("consumer name must contain 1 to 128 non-whitespace bytes");
        }
        if worker_id.trim().is_empty() || worker_id.len() > 128 {
            return Err("worker ID must contain 1 to 128 non-whitespace bytes");
        }
        if !(1..=100).contains(&batch_size) {
            return Err("batch size must be between 1 and 100");
        }
        if !(5..=3600).contains(&lease_seconds) {
            return Err("lease duration must be between 5 and 3600 seconds");
        }
        if handlers.is_empty() {
            return Err("at least one event handler must be registered");
        }

        Ok(Self {
            repository,
            consumer_name,
            worker_id,
            handlers,
            batch_size,
            lease_seconds,
            processing_timeout: Duration::from_secs(300),
            max_attempts: 10,
        })
    }

    /// Sets the maximum duration for handling one event.
    ///
    /// # Errors
    ///
    /// Returns an error when the timeout is zero or exceeds one hour.
    pub fn with_processing_timeout(mut self, timeout: Duration) -> Result<Self, &'static str> {
        if timeout.is_zero() || timeout > Duration::from_secs(3600) {
            return Err("processing timeout must be greater than zero and at most one hour");
        }
        self.processing_timeout = timeout;
        Ok(self)
    }

    /// Sets the maximum number of delivery attempts before dead-lettering.
    ///
    /// # Errors
    ///
    /// Returns an error when the maximum is outside 1..=100.
    pub fn with_max_attempts(mut self, max_attempts: i32) -> Result<Self, &'static str> {
        if !(1..=100).contains(&max_attempts) {
            return Err("maximum attempts must be between 1 and 100");
        }
        self.max_attempts = max_attempts;
        Ok(self)
    }

    /// Claims and processes up to the configured number of events.
    ///
    /// Events without a registered handler are retried with a diagnostic.
    /// A successful handler result is acknowledged only while its lease is active.
    ///
    /// # Errors
    ///
    /// Returns an error when PostgreSQL cannot claim, acknowledge, renew, or retry events.
    pub async fn process_batch(&self) -> Result<InboxBatchReport, InboxWorkerError> {
        let mut report = InboxBatchReport::default();

        // Claim individually so later events do not lose their leases while
        // an earlier handler is still running.
        for _ in 0..self.batch_size {
            let mut messages = self
                .repository
                .claim(&self.consumer_name, &self.worker_id, 1, self.lease_seconds)
                .await
                .map_err(InboxWorkerError::Repository)?;
            let Some(message) = messages.pop() else {
                break;
            };
            report.claimed += 1;

            let Some(handler) = self.handlers.get(&message.event_type) else {
                report.unhandled += 1;
                self.schedule_retry(
                    &message,
                    "no handler registered for event type",
                    &mut report,
                )
                .await?;
                continue;
            };

            let token = message.lock_token.ok_or(InboxWorkerError::InvalidLease)?;
            let event = match IncomingEvent::new(
                message.event_id,
                message.aggregate_id,
                message.event_type.clone(),
                message.payload.0.clone(),
            ) {
                Ok(event) => event,
                Err(_) => {
                    self.schedule_retry(
                        &message,
                        "persisted event metadata failed validation",
                        &mut report,
                    )
                    .await?;
                    continue;
                }
            };

            match self
                .handle_with_lease_renewal(handler.clone(), &event, &message, token)
                .await?
            {
                HandleAttempt::LeaseLost => {
                    report.lease_lost += 1;
                    tracing::warn!(event_id = %message.event_id, "inbox lease lost while handling event");
                }
                HandleAttempt::Completed(Ok(())) => {
                    if self
                        .repository
                        .mark_processed(&self.consumer_name, message.event_id, token)
                        .await
                        .map_err(InboxWorkerError::Repository)?
                    {
                        report.processed += 1;
                    } else {
                        report.lease_lost += 1;
                        tracing::warn!(event_id = %message.event_id, "inbox lease expired before acknowledgement");
                    }
                }
                HandleAttempt::Completed(Err(error)) => {
                    self.schedule_retry(&message, error.message(), &mut report)
                        .await?;
                }
            }
        }

        Ok(report)
    }

    async fn handle_with_lease_renewal(
        &self,
        handler: Arc<dyn EventConsumer>,
        event: &IncomingEvent,
        message: &InboxMessage,
        token: Uuid,
    ) -> Result<HandleAttempt, InboxWorkerError> {
        let mut renewal = interval(Duration::from_secs(
            (self.lease_seconds / 3).max(1).unsigned_abs(),
        ));
        renewal.set_missed_tick_behavior(MissedTickBehavior::Delay);
        renewal.tick().await;

        let deadline = sleep(self.processing_timeout);
        tokio::pin!(deadline);
        let handling = handler.handle(event);
        tokio::pin!(handling);

        loop {
            tokio::select! {
                result = &mut handling => return Ok(HandleAttempt::Completed(result)),
                _ = renewal.tick() => {
                    let extended = self.repository
                        .extend_lease(&self.consumer_name, message.event_id, token, self.lease_seconds)
                        .await
                        .map_err(InboxWorkerError::Repository)?;
                    if !extended {
                        return Ok(HandleAttempt::LeaseLost);
                    }
                }
                () = &mut deadline => {
                    return Ok(HandleAttempt::Completed(Err(EventHandlingError::retryable(
                        "event handling exceeded its configured timeout",
                    ))));
                }
            }
        }
    }

    async fn schedule_retry(
        &self,
        message: &InboxMessage,
        diagnostic: &str,
        report: &mut InboxBatchReport,
    ) -> Result<(), InboxWorkerError> {
        let token = message.lock_token.ok_or(InboxWorkerError::InvalidLease)?;
        let diagnostic = if diagnostic.is_empty() {
            "event handling failed"
        } else if diagnostic.len() <= 2_000 {
            diagnostic
        } else {
            let mut end = 2_000;
            while !diagnostic.is_char_boundary(end) {
                end -= 1;
            }
            &diagnostic[..end]
        };
        if message.attempts >= self.max_attempts {
            if self
                .repository
                .dead_letter(
                    &self.consumer_name,
                    message.event_id,
                    token,
                    &diagnostic,
                )
                .await
                .map_err(InboxWorkerError::Repository)?
            {
                report.dead_lettered += 1;
                tracing::error!(
                    event_id = %message.event_id,
                    attempts = message.attempts,
                    "inbox event moved to dead-letter state"
                );
            } else {
                report.lease_lost += 1;
                tracing::warn!(event_id = %message.event_id, "inbox lease expired before dead-lettering");
            }
            return Ok(());
        }

        let delay = inbox_retry_delay_seconds(message.attempts);
        if self
            .repository
            .retry(
                &self.consumer_name,
                message.event_id,
                token,
                delay,
                &diagnostic,
            )
            .await
            .map_err(InboxWorkerError::Repository)?
        {
            report.retried += 1;
            tracing::warn!(event_id = %message.event_id, delay, "inbox event retry scheduled");
        } else {
            report.lease_lost += 1;
            tracing::warn!(event_id = %message.event_id, "inbox lease expired before retry scheduling");
        }
        Ok(())
    }
}

enum HandleAttempt {
    Completed(Result<(), EventHandlingError>),
    LeaseLost,
}

/// Computes capped exponential retry delay for inbox processing.
#[must_use]
pub fn inbox_retry_delay_seconds(attempts: i32) -> i64 {
    let exponent = attempts.clamp(1, 12) - 1;
    (1_i64 << exponent).min(3600)
}

/// Errors returned by the inbox dispatcher.
#[derive(Debug)]
pub enum InboxWorkerError {
    /// PostgreSQL inbox operation failed.
    Repository(orvex_infrastructure_postgres::inbox::InboxError),
    /// A claimed inbox record did not contain its lease token.
    InvalidLease,
}

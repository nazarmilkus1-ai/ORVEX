//! Contracts for consuming durable events from external transports.

use std::fmt;

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

/// A validated event envelope delivered to an application consumer.
#[derive(Clone, Debug, PartialEq)]
pub struct IncomingEvent {
    /// Globally unique event identifier used for deduplication.
    pub event_id: Uuid,
    /// Identifier of the aggregate that produced the event.
    pub aggregate_id: Uuid,
    /// Stable, versioned event type name.
    pub event_type: String,
    /// Opaque JSON event payload.
    pub payload: Value,
}

impl IncomingEvent {
    /// Creates an event envelope after validating its type name.
    ///
    /// # Errors
    ///
    /// Returns [`EventValidationError`] when the event type is empty, too long,
    /// or contains control characters.
    pub fn new(
        event_id: Uuid,
        aggregate_id: Uuid,
        event_type: impl Into<String>,
        payload: Value,
    ) -> Result<Self, EventValidationError> {
        let event_type = event_type.into();
        if event_type.trim().is_empty()
            || event_type.len() > 128
            || event_type.chars().any(char::is_control)
        {
            return Err(EventValidationError);
        }

        Ok(Self {
            event_id,
            aggregate_id,
            event_type,
            payload,
        })
    }
}

/// Invalid metadata in an incoming event envelope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EventValidationError;

impl fmt::Display for EventValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("event type must contain 1 to 128 non-control characters")
    }
}

impl std::error::Error for EventValidationError {}

/// A failure while applying an incoming event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EventHandlingError {
    message: String,
}

impl EventHandlingError {
    /// Creates a retryable handling failure with a diagnostic message.
    #[must_use]
    pub fn retryable(message: impl Into<String>) -> Self {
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

impl fmt::Display for EventHandlingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for EventHandlingError {}

/// Applies incoming events to one application-level consumer.
///
/// Implementations must be idempotent by `event_id`. The inbox acknowledgement
/// is stored separately from consumer side effects, so a process crash after a
/// successful side effect but before acknowledgement can cause redelivery.
#[async_trait]
pub trait EventConsumer: Send + Sync {
    /// Applies one event or returns a retryable failure.
    async fn handle(&self, event: &IncomingEvent) -> Result<(), EventHandlingError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_event_envelope() {
        let event = IncomingEvent::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            "server.state.changed.v1",
            serde_json::json!({"state": "online"}),
        )
        .expect("event metadata should be valid");

        assert_eq!(event.event_type, "server.state.changed.v1");
        assert_eq!(event.payload["state"], "online");
    }

    #[test]
    fn rejects_empty_event_type() {
        let result = IncomingEvent::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            "  ",
            serde_json::Value::Null,
        );

        assert_eq!(result, Err(EventValidationError));
    }

    #[test]
    fn rejects_event_type_with_control_characters() {
        let result = IncomingEvent::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            "server.started\nforged",
            serde_json::Value::Null,
        );

        assert_eq!(result, Err(EventValidationError));
    }

    #[test]
    fn rejects_event_type_over_128_bytes() {
        let result = IncomingEvent::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            "x".repeat(129),
            serde_json::Value::Null,
        );

        assert_eq!(result, Err(EventValidationError));
    }
}

//! Core ORVEX domain types and invariants.
//!
//! This crate must remain independent of HTTP, database, and runtime frameworks.

mod account;
mod server;

pub use account::AccountId;

pub use server::{
    ConnectionState, InvalidConnectionTransition, InvalidServerVersion, MAX_SERVER_NAME_LENGTH,
    Server, ServerName, ServerNameError,
};

/// Stable identifier for a connected Minecraft server.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ServerId(pub uuid::Uuid);

impl ServerId {
    /// Generates a new random server identifier.
    #[must_use]
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4())
    }

    /// Wraps an existing UUID as a server identifier.
    #[must_use]
    pub const fn from_uuid(value: uuid::Uuid) -> Self {
        Self(value)
    }

    /// Returns the underlying UUID.
    #[must_use]
    pub const fn as_uuid(self) -> uuid::Uuid {
        self.0
    }
}

impl Default for ServerId {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_ids_are_generated_independently() {
        assert_ne!(ServerId::new(), ServerId::new());
    }

    #[test]
    fn server_id_round_trips_uuid() {
        let uuid = uuid::Uuid::new_v4();

        assert_eq!(ServerId::from_uuid(uuid).as_uuid(), uuid);
    }
}

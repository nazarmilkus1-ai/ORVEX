//! Server aggregate and connection lifecycle rules.

use std::fmt;

use crate::{AccountId, ServerId};

/// Maximum length of a server display name, measured in Unicode scalar values.
pub const MAX_SERVER_NAME_LENGTH: usize = 64;

/// A validated display name for a connected Minecraft server.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ServerName(String);

impl ServerName {
    /// Creates a server name after trimming surrounding whitespace.
    ///
    /// # Errors
    ///
    /// Returns an error if the normalized name is empty, too long, or contains
    /// control characters.
    pub fn new(value: impl Into<String>) -> Result<Self, ServerNameError> {
        let value = value.into();
        let normalized = value.trim();

        if normalized.is_empty() {
            return Err(ServerNameError::Empty);
        }

        if normalized.chars().count() > MAX_SERVER_NAME_LENGTH {
            return Err(ServerNameError::TooLong);
        }

        if normalized.chars().any(char::is_control) {
            return Err(ServerNameError::ContainsControlCharacters);
        }

        Ok(Self(normalized.to_owned()))
    }

    /// Returns the normalized name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ServerName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Validation error for a server display name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServerNameError {
    Empty,
    TooLong,
    ContainsControlCharacters,
}

impl fmt::Display for ServerNameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("server name must not be empty"),
            Self::TooLong => write!(
                formatter,
                "server name must not exceed {MAX_SERVER_NAME_LENGTH} characters"
            ),
            Self::ContainsControlCharacters => {
                formatter.write_str("server name must not contain control characters")
            }
        }
    }
}

impl std::error::Error for ServerNameError {}

/// Connection state reported or derived by the ORVEX platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionState {
    Offline,
    Reconnecting,
    Online,
    Error,
    Stale,
}

impl ConnectionState {
    /// Returns whether a transition to `next` is valid.
    ///
    /// Reaching `Online` from `Error` requires a reconnecting handshake first.
    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        use ConnectionState::{Error, Offline, Online, Reconnecting, Stale};

        matches!(
            (self, next),
            (Offline, Reconnecting | Online | Error)
                | (Reconnecting, Online | Offline | Error | Stale)
                | (Online, Reconnecting | Offline | Error | Stale)
                | (Error, Reconnecting | Offline)
                | (Stale, Online | Reconnecting | Offline | Error)
        )
            || matches!(
                (self, next),
                (Offline, Offline)
                    | (Reconnecting, Reconnecting)
                    | (Online, Online)
                    | (Error, Error)
                    | (Stale, Stale)
            )
    }
}

/// A connected Minecraft server tracked by an ORVEX account.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Server {
    account_id: AccountId,
    id: ServerId,
    name: ServerName,
    connection_state: ConnectionState,
    version: i64,
}

impl Server {
    /// Creates a server in the initial offline state.
    #[must_use]
    pub fn new(account_id: AccountId, id: ServerId, name: ServerName) -> Self {
        Self {
            account_id,
            id,
            name,
            connection_state: ConnectionState::Offline,
            version: 0,
        }
    }

    /// Restores a server aggregate from validated persistent data.
    ///
    /// The version is an optimistic-concurrency token, not a business setting.
    ///
    /// # Errors
    ///
    /// Returns an error when the stored version is negative.
    pub fn restore(
        account_id: AccountId,
        id: ServerId,
        name: ServerName,
        connection_state: ConnectionState,
        version: i64,
    ) -> Result<Self, InvalidServerVersion> {
        if version < 0 {
            return Err(InvalidServerVersion);
        }

        Ok(Self {
            account_id,
            id,
            name,
            connection_state,
            version,
        })
    }

    /// Returns a copy carrying the next persisted aggregate version.
    ///
    /// # Errors
    ///
    /// Returns an error when the supplied version is negative.
    pub fn with_version(mut self, version: i64) -> Result<Self, InvalidServerVersion> {
        if version < 0 {
            return Err(InvalidServerVersion);
        }

        self.version = version;
        Ok(self)
    }

    #[must_use]
    pub const fn version(&self) -> i64 {
        self.version
    }

    #[must_use]
    pub const fn account_id(&self) -> AccountId {
        self.account_id
    }

    #[must_use]
    pub const fn id(&self) -> ServerId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &ServerName {
        &self.name
    }

    #[must_use]
    pub const fn connection_state(&self) -> ConnectionState {
        self.connection_state
    }

    /// Changes the connection state if the lifecycle transition is valid.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested transition violates the connection
    /// lifecycle rules.
    pub fn transition_connection(
        &mut self,
        next: ConnectionState,
    ) -> Result<(), InvalidConnectionTransition> {
        if !self.connection_state.can_transition_to(next) {
            return Err(InvalidConnectionTransition {
                from: self.connection_state,
                to: next,
            });
        }

        self.connection_state = next;
        Ok(())
    }
}

/// Rejected negative aggregate version.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidServerVersion;

impl fmt::Display for InvalidServerVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("server version must not be negative")
    }
}

impl std::error::Error for InvalidServerVersion {}

/// Rejected connection-state transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidConnectionTransition {
    pub from: ConnectionState,
    pub to: ConnectionState,
}

impl fmt::Display for InvalidConnectionTransition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid server connection transition: {:?} -> {:?}",
            self.from, self.to
        )
    }
}

impl std::error::Error for InvalidConnectionTransition {}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server::new(
            AccountId::new(),
            ServerId::new(),
            ServerName::new("  Survival  ").expect("valid test name"),
        )
    }

    #[test]
    fn server_name_is_trimmed() {
        let name = ServerName::new("  Survival  ").expect("valid test name");

        assert_eq!(name.as_str(), "Survival");
    }

    #[test]
    fn server_name_rejects_invalid_values() {
        assert_eq!(ServerName::new("  "), Err(ServerNameError::Empty));
        assert_eq!(
            ServerName::new("line\nbreak"),
            Err(ServerNameError::ContainsControlCharacters)
        );
        assert_eq!(
            ServerName::new("x".repeat(MAX_SERVER_NAME_LENGTH + 1)),
            Err(ServerNameError::TooLong)
        );
    }

    #[test]
    fn server_starts_offline_and_can_connect() {
        let mut server = server();

        assert_eq!(server.connection_state(), ConnectionState::Offline);
        server
            .transition_connection(ConnectionState::Reconnecting)
            .expect("offline server can reconnect");
        server
            .transition_connection(ConnectionState::Online)
            .expect("reconnecting server can become online");

        assert_eq!(server.connection_state(), ConnectionState::Online);
    }

    #[test]
    fn error_state_requires_reconnecting_before_online() {
        let mut server = server();
        server
            .transition_connection(ConnectionState::Error)
            .expect("offline server can enter error state");

        let result = server.transition_connection(ConnectionState::Online);

        assert_eq!(
            result,
            Err(InvalidConnectionTransition {
                from: ConnectionState::Error,
                to: ConnectionState::Online,
            })
        );
        assert_eq!(server.connection_state(), ConnectionState::Error);
    }

    #[test]
    fn restores_all_connection_states_and_non_negative_version() {
        for state in [
            ConnectionState::Offline,
            ConnectionState::Reconnecting,
            ConnectionState::Online,
            ConnectionState::Error,
            ConnectionState::Stale,
        ] {
            let restored = Server::restore(
                AccountId::new(),
                ServerId::new(),
                ServerName::new("Restored").expect("valid test name"),
                state,
                7,
            )
            .expect("valid persisted server");

            assert_eq!(restored.connection_state(), state);
            assert_eq!(restored.version(), 7);
        }
    }

    #[test]
    fn rejects_negative_persisted_version() {
        let result = Server::restore(
            AccountId::new(),
            ServerId::new(),
            ServerName::new("Invalid").expect("valid test name"),
            ConnectionState::Online,
            -1,
        );

        assert_eq!(result, Err(InvalidServerVersion));
    }

    #[test]
    fn repeated_state_is_idempotent() {
        let mut server = server();

        assert_eq!(
            server.transition_connection(ConnectionState::Offline),
            Ok(())
        );
        assert_eq!(server.connection_state(), ConnectionState::Offline);
    }
}

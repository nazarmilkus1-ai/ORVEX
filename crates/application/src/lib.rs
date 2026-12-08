//! ORVEX application use cases.
//!
//! This crate coordinates domain behavior through ports. It does not depend on
//! HTTP, database drivers, or infrastructure implementations.

pub mod dead_letters;
pub mod events;

pub use events::{EventConsumer, EventHandlingError, EventValidationError, IncomingEvent};

use std::fmt;

use async_trait::async_trait;

use orvex_domain::{
    AccountId, ConnectionState, InvalidConnectionTransition, Server, ServerId, ServerName,
    ServerNameError,
};

/// Persistence boundary for account-scoped Minecraft servers.
///
/// Implementations must scope every lookup and write by `account_id`. A server
/// identifier alone is never sufficient authorization to access a tenant's data.
#[async_trait]
pub trait ServerRepository: Send + Sync {
    /// Inserts a newly created server.
    async fn insert(&self, account_id: AccountId, server: Server) -> Result<(), RepositoryError>;

    /// Finds a server only within the supplied account.
    async fn find_by_id(
        &self,
        account_id: AccountId,
        server_id: ServerId,
    ) -> Result<Option<Server>, RepositoryError>;

    /// Persists an updated server aggregate within its owning account.
    ///
    /// The repository compares the aggregate version and returns the new version.
    async fn save(&self, account_id: AccountId, server: Server) -> Result<Server, RepositoryError>;
}

/// Errors returned by a repository adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepositoryError {
    Duplicate,
    Unavailable,
    Conflict,
}

impl fmt::Display for RepositoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate => formatter.write_str("server already exists"),
            Self::Unavailable => formatter.write_str("server repository is unavailable"),
            Self::Conflict => formatter.write_str("server was changed by another operation"),
        }
    }
}

impl std::error::Error for RepositoryError {}

/// Errors exposed by application use cases.
#[derive(Debug)]
pub enum ApplicationError {
    InvalidName(ServerNameError),
    ServerNotFound,
    InvalidConnectionTransition(InvalidConnectionTransition),
    Repository(RepositoryError),
}

impl fmt::Display for ApplicationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(error) => write!(formatter, "invalid server name: {error}"),
            Self::ServerNotFound => formatter.write_str("server was not found"),
            Self::InvalidConnectionTransition(error) => fmt::Display::fmt(error, formatter),
            Self::Repository(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for ApplicationError {}

impl From<RepositoryError> for ApplicationError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

/// Coordinates account-scoped server use cases.
pub struct ServerService<R> {
    repository: R,
}

impl<R> ServerService<R>
where
    R: ServerRepository,
{
    /// Creates a service backed by the supplied repository adapter.
    #[must_use]
    pub const fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Creates a server in the offline state for the given account.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::InvalidName`] when the supplied name is invalid,
    /// or [`ApplicationError::Repository`] when persistence fails.
    pub async fn create_server(
        &self,
        account_id: AccountId,
        name: impl Into<String>,
    ) -> Result<Server, ApplicationError> {
        let name = ServerName::new(name).map_err(ApplicationError::InvalidName)?;
        let server = Server::new(account_id, ServerId::new(), name);

        self.repository.insert(account_id, server.clone()).await?;

        Ok(server)
    }

    /// Returns a server only if it belongs to the supplied account.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::ServerNotFound`] when the server is not in the
    /// supplied account, or [`ApplicationError::Repository`] when persistence fails.
    pub async fn get_server(
        &self,
        account_id: AccountId,
        server_id: ServerId,
    ) -> Result<Server, ApplicationError> {
        self.repository
            .find_by_id(account_id, server_id)
            .await?
            .ok_or(ApplicationError::ServerNotFound)
    }

    /// Changes a server's connection state after validating the domain transition.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::ServerNotFound`] when the server is not in the
    /// supplied account, [`ApplicationError::InvalidConnectionTransition`] when the
    /// transition is forbidden, or [`ApplicationError::Repository`] when persistence fails.
    pub async fn change_connection_state(
        &self,
        account_id: AccountId,
        server_id: ServerId,
        next: ConnectionState,
    ) -> Result<Server, ApplicationError> {
        let mut server = self.get_server(account_id, server_id).await?;

        server
            .transition_connection(next)
            .map_err(ApplicationError::InvalidConnectionTransition)?;

        self.repository
            .save(account_id, server)
            .await
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use super::*;

    #[derive(Default)]
    struct InMemoryServerRepository {
        servers: Mutex<HashMap<(AccountId, ServerId), Server>>,
    }

    #[async_trait]
    impl ServerRepository for InMemoryServerRepository {
        async fn insert(
            &self,
            account_id: AccountId,
            server: Server,
        ) -> Result<(), RepositoryError> {
            if server.account_id() != account_id || server.version() != 0 {
                return Err(RepositoryError::Conflict);
            }

            let mut servers = self.servers.lock().expect("repository mutex poisoned");
            let key = (account_id, server.id());

            if let std::collections::hash_map::Entry::Vacant(entry) = servers.entry(key) {
                entry.insert(server);
            } else {
                return Err(RepositoryError::Duplicate);
            }
            Ok(())
        }

        async fn find_by_id(
            &self,
            account_id: AccountId,
            server_id: ServerId,
        ) -> Result<Option<Server>, RepositoryError> {
            let servers = self.servers.lock().expect("repository mutex poisoned");

            Ok(servers.get(&(account_id, server_id)).cloned())
        }

        async fn save(
            &self,
            account_id: AccountId,
            server: Server,
        ) -> Result<Server, RepositoryError> {
            if server.account_id() != account_id {
                return Err(RepositoryError::Conflict);
            }

            let mut servers = self.servers.lock().expect("repository mutex poisoned");
            let key = (account_id, server.id());

            let existing = servers.get(&key).ok_or(RepositoryError::Conflict)?;
            if existing.version() != server.version() {
                return Err(RepositoryError::Conflict);
            }

            let next_version = server
                .version()
                .checked_add(1)
                .ok_or(RepositoryError::Unavailable)?;
            let persisted = server
                .with_version(next_version)
                .map_err(|_| RepositoryError::Unavailable)?;
            servers.insert(key, persisted.clone());

            Ok(persisted)
        }
    }

    #[tokio::test]
    async fn creates_server_in_offline_state() {
        let service = ServerService::new(InMemoryServerRepository::default());
        let account_id = AccountId::new();

        let server = service
            .create_server(account_id, "  Survival  ")
            .await
            .expect("server should be created");

        assert_eq!(server.account_id(), account_id);
        assert_eq!(server.name().as_str(), "Survival");
        assert_eq!(server.connection_state(), ConnectionState::Offline);
    }

    #[tokio::test]
    async fn rejects_invalid_server_name_before_persistence() {
        let service = ServerService::new(InMemoryServerRepository::default());

        let result = service.create_server(AccountId::new(), " ").await;

        assert!(matches!(
            result,
            Err(ApplicationError::InvalidName(ServerNameError::Empty))
        ));
    }

    #[tokio::test]
    async fn account_scope_prevents_cross_account_lookup() {
        let service = ServerService::new(InMemoryServerRepository::default());
        let owner = AccountId::new();
        let another_account = AccountId::new();
        let server = service
            .create_server(owner, "Private server")
            .await
            .expect("server should be created");

        let result = service.get_server(another_account, server.id()).await;

        assert!(matches!(result, Err(ApplicationError::ServerNotFound)));
    }

    #[tokio::test]
    async fn changes_connection_state_through_domain_rules() {
        let service = ServerService::new(InMemoryServerRepository::default());
        let account_id = AccountId::new();
        let server = service
            .create_server(account_id, "Survival")
            .await
            .expect("server should be created");

        let updated = service
            .change_connection_state(account_id, server.id(), ConnectionState::Reconnecting)
            .await
            .expect("offline server can reconnect");

        assert_eq!(updated.connection_state(), ConnectionState::Reconnecting);
        assert_eq!(updated.version(), 1);
    }

    #[tokio::test]
    async fn repository_rejects_insert_with_non_initial_version() {
        let repository = InMemoryServerRepository::default();
        let account_id = AccountId::new();
        let server = Server::new(
            account_id,
            ServerId::new(),
            ServerName::new("Private server").expect("valid test name"),
        )
        .with_version(4)
        .expect("non-negative version is valid");

        let result = repository.insert(account_id, server).await;

        assert_eq!(result, Err(RepositoryError::Conflict));
    }

    #[tokio::test]
    async fn repository_rejects_insert_under_another_account() {
        let repository = InMemoryServerRepository::default();
        let owner = AccountId::new();
        let different_account = AccountId::new();
        let server = Server::new(
            owner,
            ServerId::new(),
            ServerName::new("Private server").expect("valid test name"),
        );

        let result = repository.insert(different_account, server).await;

        assert_eq!(result, Err(RepositoryError::Conflict));
    }

    #[tokio::test]
    async fn stale_server_version_is_rejected() {
        let repository = InMemoryServerRepository::default();
        let account_id = AccountId::new();
        let server = Server::new(
            account_id,
            ServerId::new(),
            ServerName::new("Survival").expect("valid test name"),
        );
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
        assert_eq!(
            repository.save(account_id, stale_copy).await,
            Err(RepositoryError::Conflict)
        );
    }

    #[tokio::test]
    async fn rejects_invalid_connection_state_transition() {
        let service = ServerService::new(InMemoryServerRepository::default());
        let account_id = AccountId::new();
        let server = service
            .create_server(account_id, "Survival")
            .await
            .expect("server should be created");

        let _ = service
            .change_connection_state(account_id, server.id(), ConnectionState::Error)
            .await
            .expect("offline server can enter error");

        let result = service
            .change_connection_state(account_id, server.id(), ConnectionState::Online)
            .await;

        assert!(matches!(
            result,
            Err(ApplicationError::InvalidConnectionTransition(_))
        ));
    }
}

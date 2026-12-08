//! Authorized application workflows for inspecting and replaying dead-letter events.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use orvex_domain::{AccountId, ServerId};
use std::fmt;
use uuid::Uuid;

use crate::{RepositoryError, ServerRepository};

/// Fine-grained permissions for dead-letter operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeadLetterPermission {
    View,
    Replay,
}

impl DeadLetterPermission {
    /// Stable permission key used by authorization adapters.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::View => "dead_letter.view",
            Self::Replay => "dead_letter.replay",
        }
    }
}

/// A metadata-only dead-letter record. Event payloads are never exposed here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeadLetterRecord {
    pub consumer_name: String,
    pub event_id: Uuid,
    pub aggregate_id: Uuid,
    pub event_type: String,
    pub received_at: DateTime<Utc>,
    pub attempts: i32,
    pub dead_lettered_at: DateTime<Utc>,
    pub last_error: Option<String>,
}

/// Stable cursor for descending dead-letter pagination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeadLetterCursor {
    pub dead_lettered_at: DateTime<Utc>,
    pub event_id: Uuid,
}

/// Authorization boundary. Implementations must evaluate the permission for
/// this actor, account and server; UI visibility is not an authorization check.
#[async_trait]
pub trait DeadLetterAuthorization: Send + Sync {
    async fn is_allowed(
        &self,
        actor_id: Uuid,
        account_id: AccountId,
        server_id: ServerId,
        permission: DeadLetterPermission,
    ) -> Result<bool, AuthorizationError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorizationError {
    Unavailable,
}

impl fmt::Display for AuthorizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("authorization service is unavailable"),
        }
    }
}

impl std::error::Error for AuthorizationError {}

/// Persistence boundary for server-scoped dead-letter operations.
///
/// Replay implementations must atomically requeue the event and append its audit
/// record. The actor and reason are mandatory audit attributes.
#[async_trait]
pub trait DeadLetterRepository: Send + Sync {
    async fn list_for_server(
        &self,
        server_id: ServerId,
        consumer: &str,
        limit: i64,
        before: Option<DeadLetterCursor>,
    ) -> Result<Vec<DeadLetterRecord>, DeadLetterRepositoryError>;

    async fn replay_for_server(
        &self,
        server_id: ServerId,
        consumer: &str,
        event_id: Uuid,
        actor_id: Uuid,
        reason: &str,
    ) -> Result<bool, DeadLetterRepositoryError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeadLetterRepositoryError {
    InvalidInput,
    Unavailable,
}

impl fmt::Display for DeadLetterRepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput => f.write_str("invalid dead-letter request"),
            Self::Unavailable => f.write_str("dead-letter storage is unavailable"),
        }
    }
}

impl std::error::Error for DeadLetterRepositoryError {}

#[derive(Debug)]
pub enum DeadLetterError {
    ServerNotFound,
    Forbidden,
    InvalidInput,
    AuthorizationUnavailable,
    RepositoryUnavailable,
}

impl fmt::Display for DeadLetterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ServerNotFound => f.write_str("server was not found"),
            Self::Forbidden => f.write_str("permission denied"),
            Self::InvalidInput => f.write_str("invalid dead-letter request"),
            Self::AuthorizationUnavailable => f.write_str("authorization is unavailable"),
            Self::RepositoryUnavailable => f.write_str("dead-letter storage is unavailable"),
        }
    }
}

impl std::error::Error for DeadLetterError {}

/// Coordinates tenant-scoped, permission-checked dead-letter workflows.
pub struct DeadLetterService<S, A, D> {
    servers: S,
    authorization: A,
    dead_letters: D,
}

impl<S, A, D> DeadLetterService<S, A, D>
where
    S: ServerRepository,
    A: DeadLetterAuthorization,
    D: DeadLetterRepository,
{
    #[must_use]
    pub const fn new(servers: S, authorization: A, dead_letters: D) -> Self {
        Self {
            servers,
            authorization,
            dead_letters,
        }
    }

    /// Lists metadata for dead-letter events belonging to a server in this account.
    ///
    /// # Errors
    ///
    /// Returns an error when input is invalid, the server is unavailable or
    /// outside the account, authorization fails, or storage is unavailable.
    pub async fn list(
        &self,
        actor_id: Uuid,
        account_id: AccountId,
        server_id: ServerId,
        consumer: &str,
        limit: i64,
        before: Option<DeadLetterCursor>,
    ) -> Result<Vec<DeadLetterRecord>, DeadLetterError> {
        validate_list_input(actor_id, consumer, limit)?;
        self.ensure_server_and_permission(
            actor_id,
            account_id,
            server_id,
            DeadLetterPermission::View,
        )
        .await?;
        self.dead_letters
            .list_for_server(server_id, consumer, limit, before)
            .await
            .map_err(map_repository_error)
    }

    /// Requeues one dead-letter event after checking its server-scoped permission.
    ///
    /// The repository must write the audit record in the same transaction as
    /// the requeue. A false result means the event is no longer replayable.
    ///
    /// # Errors
    ///
    /// Returns an error when input is invalid, the server is unavailable or
    /// outside the account, authorization fails, or storage is unavailable.
    pub async fn replay(
        &self,
        actor_id: Uuid,
        account_id: AccountId,
        server_id: ServerId,
        consumer: &str,
        event_id: Uuid,
        reason: &str,
    ) -> Result<bool, DeadLetterError> {
        if actor_id.is_nil()
            || event_id.is_nil()
            || consumer.trim().is_empty()
            || consumer.len() > 128
            || reason.trim().is_empty()
            || reason.len() > 1_000
        {
            return Err(DeadLetterError::InvalidInput);
        }
        self.ensure_server_and_permission(
            actor_id,
            account_id,
            server_id,
            DeadLetterPermission::Replay,
        )
        .await?;
        self.dead_letters
            .replay_for_server(server_id, consumer, event_id, actor_id, reason)
            .await
            .map_err(map_repository_error)
    }

    async fn ensure_server_and_permission(
        &self,
        actor_id: Uuid,
        account_id: AccountId,
        server_id: ServerId,
        permission: DeadLetterPermission,
    ) -> Result<(), DeadLetterError> {
        let server = self
            .servers
            .find_by_id(account_id, server_id)
            .await
            .map_err(|_| DeadLetterError::RepositoryUnavailable)?
            .ok_or(DeadLetterError::ServerNotFound)?;
        if server.account_id() != account_id {
            return Err(DeadLetterError::ServerNotFound);
        }
        let allowed = self
            .authorization
            .is_allowed(actor_id, account_id, server_id, permission)
            .await
            .map_err(|_| DeadLetterError::AuthorizationUnavailable)?;
        if !allowed {
            return Err(DeadLetterError::Forbidden);
        }
        Ok(())
    }
}

fn validate_list_input(actor_id: Uuid, consumer: &str, limit: i64) -> Result<(), DeadLetterError> {
    if actor_id.is_nil()
        || consumer.trim().is_empty()
        || consumer.len() > 128
        || !(1..=100).contains(&limit)
    {
        return Err(DeadLetterError::InvalidInput);
    }
    Ok(())
}

fn map_repository_error(error: DeadLetterRepositoryError) -> DeadLetterError {
    match error {
        DeadLetterRepositoryError::InvalidInput => DeadLetterError::InvalidInput,
        DeadLetterRepositoryError::Unavailable => DeadLetterError::RepositoryUnavailable,
    }
}

impl From<RepositoryError> for DeadLetterError {
    fn from(_: RepositoryError) -> Self {
        Self::RepositoryUnavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RepositoryError, ServerRepository};
    use async_trait::async_trait;
    use orvex_domain::{Server, ServerName};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Servers(Arc<Mutex<Vec<Server>>>);

    #[async_trait]
    impl ServerRepository for Servers {
        async fn insert(&self, _: AccountId, _: Server) -> Result<(), RepositoryError> {
            Ok(())
        }
        async fn find_by_id(
            &self,
            account: AccountId,
            id: ServerId,
        ) -> Result<Option<Server>, RepositoryError> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .iter()
                .find(|s| s.account_id() == account && s.id() == id)
                .cloned())
        }
        async fn save(&self, _: AccountId, server: Server) -> Result<Server, RepositoryError> {
            Ok(server)
        }
    }

    #[derive(Clone)]
    struct Authorization(bool);

    #[async_trait]
    impl DeadLetterAuthorization for Authorization {
        async fn is_allowed(
            &self,
            _: Uuid,
            _: AccountId,
            _: ServerId,
            _: DeadLetterPermission,
        ) -> Result<bool, AuthorizationError> {
            Ok(self.0)
        }
    }

    #[derive(Clone, Default)]
    struct DeadLetters(Arc<Mutex<usize>>);

    #[async_trait]
    impl DeadLetterRepository for DeadLetters {
        async fn list_for_server(
            &self,
            _: ServerId,
            _: &str,
            _: i64,
            _: Option<DeadLetterCursor>,
        ) -> Result<Vec<DeadLetterRecord>, DeadLetterRepositoryError> {
            *self.0.lock().expect("lock") += 1;
            Ok(Vec::new())
        }
        async fn replay_for_server(
            &self,
            _: ServerId,
            _: &str,
            _: Uuid,
            _: Uuid,
            _: &str,
        ) -> Result<bool, DeadLetterRepositoryError> {
            *self.0.lock().expect("lock") += 1;
            Ok(true)
        }
    }

    fn setup(
        allowed: bool,
    ) -> (
        DeadLetterService<Servers, Authorization, DeadLetters>,
        DeadLetters,
        AccountId,
        ServerId,
    ) {
        let account = AccountId::new();
        let server_id = ServerId::new();
        let server = Server::new(
            account,
            server_id,
            ServerName::new("Test").expect("valid name"),
        );
        let servers = Servers::default();
        servers.0.lock().expect("lock").push(server);
        let dead_letters = DeadLetters::default();
        (
            DeadLetterService::new(servers, Authorization(allowed), dead_letters.clone()),
            dead_letters,
            account,
            server_id,
        )
    }

    #[tokio::test]
    async fn denied_view_does_not_query_dead_letter_storage() {
        let (service, storage, account, server) = setup(false);
        let result = service
            .list(Uuid::new_v4(), account, server, "worker", 20, None)
            .await;
        assert!(matches!(result, Err(DeadLetterError::Forbidden)));
        assert_eq!(*storage.0.lock().expect("lock"), 0);
    }

    #[tokio::test]
    async fn server_from_another_account_is_hidden() {
        let (service, storage, _, server) = setup(true);
        let result = service
            .list(Uuid::new_v4(), AccountId::new(), server, "worker", 20, None)
            .await;
        assert!(matches!(result, Err(DeadLetterError::ServerNotFound)));
        assert_eq!(*storage.0.lock().expect("lock"), 0);
    }

    #[tokio::test]
    async fn replay_requires_separate_replay_permission() {
        let (service, storage, account, server) = setup(false);
        let result = service
            .replay(
                Uuid::new_v4(),
                account,
                server,
                "worker",
                Uuid::new_v4(),
                "manual retry",
            )
            .await;
        assert!(matches!(result, Err(DeadLetterError::Forbidden)));
        assert_eq!(*storage.0.lock().expect("lock"), 0);
    }

    #[test]
    fn permission_keys_are_stable_and_distinct() {
        assert_eq!(DeadLetterPermission::View.key(), "dead_letter.view");
        assert_eq!(DeadLetterPermission::Replay.key(), "dead_letter.replay");
        assert_ne!(DeadLetterPermission::View, DeadLetterPermission::Replay);
    }
}

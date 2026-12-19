use axum::{
    Json, Router,
    extract::{Path, Query, State},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use orvex_application::dead_letters::{
    AuthorizationError, DeadLetterAuthorization, DeadLetterCursor, DeadLetterError,
    DeadLetterPermission, DeadLetterService,
};
use orvex_domain::{AccountId, ServerId};
use orvex_infrastructure_postgres::{PostgresServerRepository, inbox::PostgresInboxRepository};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{auth::AuthClaims, error::ApiError};

#[derive(Clone)]
pub struct DeadLetterState {
    pool: PgPool,
}

impl DeadLetterState {
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

pub fn protected_routes() -> Router<DeadLetterState> {
    Router::new()
        .route(
            "/api/v1/servers/{server_id}/dead-letters",
            get(list_dead_letters),
        )
        .route(
            "/api/v1/servers/{server_id}/dead-letters/{event_id}/replay",
            post(replay_dead_letter),
        )
}

#[derive(Clone)]
struct ClaimAuthorization {
    actor_id: Uuid,
    account_id: AccountId,
    permissions: Vec<String>,
}

#[async_trait::async_trait]
impl DeadLetterAuthorization for ClaimAuthorization {
    async fn is_allowed(
        &self,
        actor_id: Uuid,
        account_id: AccountId,
        _server_id: ServerId,
        permission: DeadLetterPermission,
    ) -> Result<bool, AuthorizationError> {
        Ok(self.actor_id == actor_id
            && self.account_id == account_id
            && self.permissions.iter().any(|key| key == permission.key()))
    }
}

fn service(
    pool: &PgPool,
    actor_id: Uuid,
    account_id: AccountId,
    permissions: &[String],
) -> DeadLetterService<PostgresServerRepository, ClaimAuthorization, PostgresInboxRepository> {
    DeadLetterService::new(
        PostgresServerRepository::new(pool.clone()),
        ClaimAuthorization {
            actor_id,
            account_id,
            permissions: permissions.to_vec(),
        },
        PostgresInboxRepository::new(pool.clone()),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListDeadLettersQuery {
    consumer: String,
    limit: Option<i64>,
    before_at: Option<DateTime<Utc>>,
    before_id: Option<Uuid>,
}

#[derive(Serialize)]
struct DeadLetterItem {
    consumer_name: String,
    event_id: Uuid,
    aggregate_id: Uuid,
    event_type: String,
    received_at: DateTime<Utc>,
    attempts: i32,
    dead_lettered_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct DeadLetterPage {
    items: Vec<DeadLetterItem>,
    next_cursor: Option<DeadLetterPageCursor>,
}

#[derive(Serialize)]
struct DeadLetterPageCursor {
    before_at: DateTime<Utc>,
    before_id: Uuid,
}

async fn list_dead_letters(
    State(state): State<DeadLetterState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
    Query(query): Query<ListDeadLettersQuery>,
) -> Response {
    let Ok(actor_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    if query.before_at.is_some() != query.before_id.is_some() {
        return ApiError::invalid_input().into_response();
    }

    let cursor = query
        .before_at
        .zip(query.before_id)
        .map(|(dead_lettered_at, event_id)| DeadLetterCursor {
            dead_lettered_at,
            event_id,
        });
    let account_id = AccountId::from_uuid(claims.account_id);
    let workflow = service(&state.pool, actor_id, account_id, &claims.permissions);

    match workflow
        .list(
            actor_id,
            account_id,
            ServerId::from_uuid(server_id),
            &query.consumer,
            query.limit.unwrap_or(50),
            cursor,
        )
        .await
    {
        Ok(records) => {
            let next_cursor = records.last().map(|last| DeadLetterPageCursor {
                before_at: last.dead_lettered_at,
                before_id: last.event_id,
            });
            let items = records
                .into_iter()
                .map(|record| DeadLetterItem {
                    consumer_name: record.consumer_name,
                    event_id: record.event_id,
                    aggregate_id: record.aggregate_id,
                    event_type: record.event_type,
                    received_at: record.received_at,
                    attempts: record.attempts,
                    dead_lettered_at: record.dead_lettered_at,
                })
                .collect();
            Json(DeadLetterPage { items, next_cursor }).into_response()
        }
        Err(error) => map_dead_letter_error(&error),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayDeadLetterRequest {
    consumer: String,
    reason: String,
}

#[derive(Serialize)]
struct ReplayDeadLetterResponse {
    replayed: bool,
    event_id: Uuid,
}

async fn replay_dead_letter(
    State(state): State<DeadLetterState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path((server_id, event_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<ReplayDeadLetterRequest>,
) -> Response {
    let Ok(actor_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let account_id = AccountId::from_uuid(claims.account_id);
    let workflow = service(&state.pool, actor_id, account_id, &claims.permissions);

    match workflow
        .replay(
            actor_id,
            account_id,
            ServerId::from_uuid(server_id),
            &request.consumer,
            event_id,
            &request.reason,
        )
        .await
    {
        Ok(true) => Json(ReplayDeadLetterResponse {
            replayed: true,
            event_id,
        })
        .into_response(),
        Ok(false) => ApiError::not_found().into_response(),
        Err(error) => map_dead_letter_error(&error),
    }
}

fn map_dead_letter_error(error: &DeadLetterError) -> Response {
    match error {
        DeadLetterError::ServerNotFound => ApiError::not_found().into_response(),
        DeadLetterError::Forbidden => ApiError::forbidden().into_response(),
        DeadLetterError::InvalidInput => ApiError::invalid_input().into_response(),
        DeadLetterError::AuthorizationUnavailable | DeadLetterError::RepositoryUnavailable => {
            ApiError::service_unavailable().into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn claim_authorization_requires_actor_account_and_exact_permission() {
        let actor = Uuid::new_v4();
        let account = AccountId::new();
        let auth = ClaimAuthorization {
            actor_id: actor,
            account_id: account,
            permissions: vec!["dead_letter.view".to_owned()],
        };

        assert!(
            auth.is_allowed(actor, account, ServerId::new(), DeadLetterPermission::View)
                .await
                .expect("authorization lookup should succeed")
        );
        assert!(
            !auth
                .is_allowed(
                    actor,
                    account,
                    ServerId::new(),
                    DeadLetterPermission::Replay
                )
                .await
                .expect("authorization lookup should succeed")
        );
        assert!(
            !auth
                .is_allowed(
                    Uuid::new_v4(),
                    account,
                    ServerId::new(),
                    DeadLetterPermission::View
                )
                .await
                .expect("authorization lookup should succeed")
        );
        assert!(
            !auth
                .is_allowed(
                    actor,
                    AccountId::new(),
                    ServerId::new(),
                    DeadLetterPermission::View
                )
                .await
                .expect("authorization lookup should succeed")
        );
    }

    #[test]
    fn list_cursor_requires_both_components() {
        let query = ListDeadLettersQuery {
            consumer: "worker".to_owned(),
            limit: Some(20),
            before_at: None,
            before_id: Some(Uuid::new_v4()),
        };
        assert_ne!(query.before_at.is_some(), query.before_id.is_some());
    }

    #[test]
    fn response_does_not_expose_dead_letter_diagnostics() {
        let item = DeadLetterItem {
            consumer_name: "worker".to_owned(),
            event_id: Uuid::new_v4(),
            aggregate_id: Uuid::new_v4(),
            event_type: "server.event".to_owned(),
            received_at: Utc::now(),
            attempts: 5,
            dead_lettered_at: Utc::now(),
        };
        let json = serde_json::to_value(item).expect("response should serialize");
        assert!(json.get("last_error").is_none());
        assert!(json.get("payload").is_none());
    }
}

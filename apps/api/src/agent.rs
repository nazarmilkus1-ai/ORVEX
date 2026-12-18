use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use chrono::{DateTime, Utc};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool, types::Json as SqlJson};
use std::time::Duration;
use uuid::Uuid;

use crate::{
    auth::{self, AuthClaims},
    error::ApiError,
};

const PROTOCOL_VERSION: u16 = 1;
const PAIRING_TOKEN_TTL_MINUTES: i64 = 10;
const HEARTBEAT_TIMEOUT_SECONDS: u64 = 45;
const MAX_AGENT_MESSAGE_BYTES: usize = 64 * 1024;
const SERVER_COMMAND_MAX_PER_MINUTE: i32 = 30;
const SERVER_COMMAND_MAX_PENDING: i64 = 50;
const MODERATION_ACTION_MAX_PER_MINUTE: i32 = 20;
const MODERATION_ACTION_MAX_PENDING: i64 = 100;
const SECRET_HEX: &[u8; 16] = b"0123456789abcdef";

#[derive(Clone)]
pub struct AgentState {
    pool: PgPool,
}

impl AgentState {
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

pub fn public_routes() -> Router<AgentState> {
    Router::new()
        .route("/api/v1/agent/pair", post(pair_agent))
        .route("/api/v1/agent/connect", get(connect_agent))
}

pub fn protected_routes() -> Router<AgentState> {
    Router::new()
        .route("/api/v1/servers", get(list_servers).post(create_server))
        .route("/api/v1/servers/{server_id}/metrics", get(server_metrics))
        .route("/api/v1/servers/{server_id}/logs", get(list_server_logs))
        .route(
            "/api/v1/servers/{server_id}/players",
            get(list_server_players),
        )
        .route(
            "/api/v1/servers/{server_id}/moderation-actions",
            get(list_moderation_actions).post(create_moderation_action),
        )
        .route(
            "/api/v1/servers/{server_id}/moderation-actions/{action_id}",
            get(get_moderation_action),
        )
        .route(
            "/api/v1/servers/{server_id}/commands",
            get(list_server_commands).post(create_server_command),
        )
        .route(
            "/api/v1/servers/{server_id}/commands/{command_id}",
            get(get_server_command),
        )
        .route(
            "/api/v1/servers/{server_id}/pairing-token",
            post(regenerate_pairing_token),
        )
        .route(
            "/api/v1/servers/{server_id}/agent-credential",
            delete(disconnect_agent),
        )
}

#[derive(Deserialize)]
struct CreateServerRequest {
    name: String,
}

#[derive(Serialize)]
struct CreateServerResponse {
    id: Uuid,
    name: String,
    connection_state: &'static str,
    pairing_token: String,
    pairing_expires_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct PairingTokenResponse {
    pairing_token: String,
    expires_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct PairRequest {
    pairing_token: String,
}

#[derive(Serialize)]
struct PairResponse {
    server_id: Uuid,
    credential: String,
    protocol_version: u16,
}

#[derive(Serialize, FromRow)]
struct ServerListItem {
    id: Uuid,
    name: String,
    connection_state: String,
    created_at: DateTime<Utc>,
    last_seen_at: Option<DateTime<Utc>>,
    agent_version: Option<String>,
    paper_version: Option<String>,
    minecraft_version: Option<String>,
    java_version: Option<String>,
    protocol_version: Option<i32>,
    capabilities: Option<SqlJson<Value>>,
    current_status: Option<SqlJson<Value>>,
}

#[derive(Deserialize)]
struct MetricsQuery {
    range: Option<String>,
}

#[derive(Serialize, FromRow)]
struct ServerMetricPoint {
    bucket: DateTime<Utc>,
    avg_tps: Option<f64>,
    avg_mspt: Option<f64>,
    avg_memory_used_bytes: Option<f64>,
    avg_memory_max_bytes: Option<f64>,
    avg_online_players: Option<f64>,
    max_players: Option<i32>,
    sample_count: i64,
}

#[derive(Deserialize)]
struct CreateServerCommandRequest {
    command: String,
}

#[derive(Deserialize)]
struct ServerLogBatch {
    batch_id: Uuid,
    entries: Vec<ServerLogInput>,
}

#[derive(Deserialize)]
struct ServerLogInput {
    event_id: Uuid,
    occurred_at_ms: i64,
    level: String,
    logger: String,
    message: String,
}

#[derive(Deserialize)]
struct ServerLogsQuery {
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct PlayerSnapshot {
    snapshot_id: Uuid,
    observed_at_ms: i64,
    players: Vec<PlayerSnapshotEntry>,
}

#[derive(Deserialize)]
struct PlayerSnapshotEntry {
    uuid: Uuid,
    username: String,
}

#[derive(Serialize, FromRow)]
struct ServerPlayer {
    player_uuid: Uuid,
    username: String,
    first_seen_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    online: bool,
}

#[derive(FromRow)]
struct PlayerSnapshotCursor {
    account_id: Uuid,
    last_player_snapshot_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, FromRow)]
struct ServerLog {
    id: i64,
    event_id: Uuid,
    occurred_at: DateTime<Utc>,
    level: String,
    logger: String,
    message: String,
}

#[derive(Serialize, FromRow)]
struct ServerCommand {
    id: Uuid,
    command: String,
    status: String,
    result_message: Option<String>,
    result_output: Option<String>,
    output_truncated: bool,
    created_at: DateTime<Utc>,
    dispatched_at: Option<DateTime<Utc>>,
    started_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    expires_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct PendingCommand {
    id: Uuid,
    command: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateModerationActionRequest {
    action: String,
    player_uuid: Uuid,
    reason: Option<String>,
    expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct ModerationActionsQuery {
    limit: Option<i64>,
}

#[derive(Serialize, FromRow)]
struct ModerationAction {
    id: Uuid,
    player_uuid: Uuid,
    action: String,
    reason: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    status: String,
    result_code: Option<String>,
    result_message: Option<String>,
    delivery_attempts: i32,
    created_at: DateTime<Utc>,
    delivery_expires_at: DateTime<Utc>,
    dispatched_at: Option<DateTime<Utc>>,
    started_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
}

#[derive(FromRow)]
struct PendingModerationAction {
    id: Uuid,
    player_uuid: Uuid,
    action: String,
    reason: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    delivery_expires_at: DateTime<Utc>,
}

async fn list_server_players(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
) -> Response {
    if !has_permission(&claims, "players.read") {
        return auth::forbidden();
    }

    let players = sqlx::query_as::<_, ServerPlayer>(
        "SELECT p.player_uuid, p.username, p.first_seen_at, p.last_seen_at, p.online
         FROM server_players p
         JOIN servers s ON s.id = p.server_id AND s.account_id = p.account_id
         WHERE p.server_id = $1 AND p.account_id = $2
           AND p.online = TRUE
           AND s.connection_state = 'online'
           AND s.last_seen_at >= NOW() - INTERVAL '45 seconds'
         ORDER BY p.username COLLATE \"C\" ASC",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_all(&state.pool)
    .await;

    match players {
        Ok(players) => Json(players).into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server players could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

fn valid_player_snapshot(snapshot: &PlayerSnapshot) -> bool {
    if snapshot.players.len() > 200 {
        return false;
    }
    let Some(observed_at) = DateTime::<Utc>::from_timestamp_millis(snapshot.observed_at_ms) else {
        return false;
    };
    let age = Utc::now() - observed_at;
    if age.num_seconds() > 120 || age.num_seconds() < -60 {
        return false;
    }

    let mut ids = std::collections::HashSet::with_capacity(snapshot.players.len());
    snapshot.players.iter().all(|player| {
        !player.username.is_empty()
            && player.username.len() <= 16
            && player
                .username
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            && ids.insert(player.uuid)
    })
}

async fn save_agent_players(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    snapshot: &PlayerSnapshot,
) -> Result<bool, sqlx::Error> {
    let observed_at = DateTime::<Utc>::from_timestamp_millis(snapshot.observed_at_ms)
        .expect("validated player snapshot timestamp");
    let mut transaction = state.pool.begin().await?;
    let cursor = sqlx::query_as::<_, PlayerSnapshotCursor>(
        "SELECT account_id, last_player_snapshot_at
         FROM servers
         WHERE id = $1 AND agent_connection_id = $2
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let Some(cursor) = cursor else {
        return Ok(false);
    };

    if cursor
        .last_player_snapshot_at
        .is_some_and(|last| observed_at <= last)
    {
        transaction.commit().await?;
        return Ok(true);
    }

    let player_ids: Vec<Uuid> = snapshot.players.iter().map(|player| player.uuid).collect();
    for player in &snapshot.players {
        sqlx::query(
            "INSERT INTO server_players (
                server_id, account_id, player_uuid, username,
                first_seen_at, last_seen_at, online, connection_id, last_snapshot_id
             )
             VALUES ($1, $2, $3, $4, $5, $5, TRUE, $6, $7)
             ON CONFLICT (server_id, player_uuid) DO UPDATE
             SET username = EXCLUDED.username,
                 first_seen_at = CASE
                     WHEN server_players.online
                      AND server_players.connection_id = EXCLUDED.connection_id
                     THEN server_players.first_seen_at
                     ELSE EXCLUDED.first_seen_at
                 END,
                 last_seen_at = EXCLUDED.last_seen_at,
                 online = TRUE,
                 connection_id = EXCLUDED.connection_id,
                 last_snapshot_id = EXCLUDED.last_snapshot_id,
                 updated_at = NOW()",
        )
        .bind(server_id)
        .bind(cursor.account_id)
        .bind(player.uuid)
        .bind(&player.username)
        .bind(observed_at)
        .bind(connection_id)
        .bind(snapshot.snapshot_id)
        .execute(&mut *transaction)
        .await?;
    }

    sqlx::query(
        "UPDATE server_players
         SET online = FALSE, updated_at = NOW()
         WHERE server_id = $1 AND online = TRUE
           AND NOT (player_uuid = ANY($2))",
    )
    .bind(server_id)
    .bind(&player_ids)
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        "DELETE FROM server_players
         WHERE server_id = $1 AND online = FALSE
           AND last_seen_at < NOW() - INTERVAL '30 days'",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        "UPDATE servers
         SET last_player_snapshot_at = $3, last_player_snapshot_id = $4
         WHERE id = $1 AND agent_connection_id = $2",
    )
    .bind(server_id)
    .bind(connection_id)
    .bind(observed_at)
    .bind(snapshot.snapshot_id)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(true)
}

async fn list_server_logs(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
    Query(query): Query<ServerLogsQuery>,
) -> Response {
    if !has_permission(&claims, "logs.read") {
        return auth::forbidden();
    }

    let limit = query.limit.unwrap_or(100);
    if !(1..=200).contains(&limit) {
        return ApiError::invalid_input().into_response();
    }

    let logs = sqlx::query_as::<_, ServerLog>(
        "SELECT id, event_id, occurred_at, level, logger, message
         FROM server_logs
         WHERE server_id = $1 AND account_id = $2
         ORDER BY id DESC
         LIMIT $3",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await;

    match logs {
        Ok(logs) => Json(logs).into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server logs could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn server_metrics(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
    Query(query): Query<MetricsQuery>,
) -> Response {
    if !has_permission(&claims, "servers.read") {
        return auth::forbidden();
    }

    let (hours, bucket_interval) = match query.range.as_deref().unwrap_or("24h") {
        "24h" => (24_i32, "5 minutes"),
        "7d" => (168_i32, "30 minutes"),
        _ => return ApiError::invalid_input().into_response(),
    };

    let owns_server = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM servers WHERE id = $1 AND account_id = $2)",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_one(&state.pool)
    .await;

    match owns_server {
        Ok(true) => {}
        Ok(false) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server metric ownership could not be checked");
            return ApiError::service_unavailable().into_response();
        }
    }

    let points = sqlx::query_as::<_, ServerMetricPoint>(
        "SELECT date_bin($3::interval, recorded_at, TIMESTAMPTZ '2000-01-01 00:00:00+00') AS bucket,
                AVG(tps)::DOUBLE PRECISION AS avg_tps,
                AVG(mspt)::DOUBLE PRECISION AS avg_mspt,
                AVG(memory_used_bytes)::DOUBLE PRECISION AS avg_memory_used_bytes,
                AVG(memory_max_bytes)::DOUBLE PRECISION AS avg_memory_max_bytes,
                AVG(online_players)::DOUBLE PRECISION AS avg_online_players,
                MAX(max_players)::INTEGER AS max_players,
                COUNT(*)::BIGINT AS sample_count
         FROM server_metric_samples
         WHERE server_id = $1 AND recorded_at >= NOW() - make_interval(hours => $2)
         GROUP BY bucket
         ORDER BY bucket ASC",
    )
    .bind(server_id)
    .bind(hours)
    .bind(bucket_interval)
    .fetch_all(&state.pool)
    .await;

    match points {
        Ok(points) => Json(points).into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server metric history could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

fn valid_server_command(command: &str) -> Option<String> {
    let trimmed = command.trim();
    let normalized = trimmed.strip_prefix('/').unwrap_or(trimmed);
    if normalized.is_empty()
        || normalized.chars().count() > 256
        || normalized.chars().any(char::is_control)
    {
        return None;
    }
    Some(normalized.to_owned())
}

async fn reserve_server_command_rate_limit(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    account_id: Uuid,
    server_id: Uuid,
    actor_user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "DELETE FROM server_command_rate_limits
         WHERE updated_at < NOW() - INTERVAL '1 day'",
    )
    .execute(&mut **transaction)
    .await?;

    let reserved = sqlx::query_scalar::<_, bool>(
        "INSERT INTO server_command_rate_limits
             (account_id, server_id, actor_user_id, window_started_at, request_count, updated_at)
         VALUES ($1, $2, $3, NOW(), 1, NOW())
         ON CONFLICT (account_id, server_id, actor_user_id) DO UPDATE SET
             window_started_at = CASE
                 WHEN server_command_rate_limits.window_started_at
                      <= NOW() - INTERVAL '1 minute'
                 THEN NOW()
                 ELSE server_command_rate_limits.window_started_at
             END,
             request_count = CASE
                 WHEN server_command_rate_limits.window_started_at
                      <= NOW() - INTERVAL '1 minute'
                 THEN 1
                 ELSE server_command_rate_limits.request_count + 1
             END,
             updated_at = NOW()
         WHERE server_command_rate_limits.window_started_at
                   <= NOW() - INTERVAL '1 minute'
            OR server_command_rate_limits.request_count < $4
         RETURNING TRUE",
    )
    .bind(account_id)
    .bind(server_id)
    .bind(actor_user_id)
    .bind(SERVER_COMMAND_MAX_PER_MINUTE)
    .fetch_optional(&mut **transaction)
    .await?;

    Ok(reserved.unwrap_or(false))
}

fn valid_command_output(output: &str) -> bool {
    output.len() <= 8192
        && output.lines().count() <= 100
        && !output
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
}

fn valid_server_log_batch(batch: &ServerLogBatch) -> bool {
    !batch.entries.is_empty()
        && batch.entries.len() <= 20
        && batch.entries.iter().all(|entry| {
            let Some(occurred_at) = DateTime::<Utc>::from_timestamp_millis(entry.occurred_at_ms)
            else {
                return false;
            };
            let age = Utc::now() - occurred_at;
            matches!(entry.level.as_str(), "INFO" | "WARN" | "ERROR" | "DEBUG")
                && !entry.logger.trim().is_empty()
                && entry.logger.len() <= 128
                && !entry.message.trim().is_empty()
                && entry.message.len() <= 2048
                && age.num_days() <= 7
                && age.num_minutes() >= -5
                && !entry.logger.chars().any(char::is_control)
                && !entry.message.chars().any(|character| {
                    character.is_control() && !matches!(character, '\n' | '\r' | '\t')
                })
        })
}

async fn save_agent_logs(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    batch: &ServerLogBatch,
) -> Result<bool, sqlx::Error> {
    let mut transaction = state.pool.begin().await?;
    let account_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT account_id FROM servers
         WHERE id = $1 AND agent_connection_id = $2
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let Some(account_id) = account_id else {
        return Ok(false);
    };

    for entry in &batch.entries {
        let occurred_at = DateTime::<Utc>::from_timestamp_millis(entry.occurred_at_ms)
            .expect("validated log timestamp");
        sqlx::query(
            "INSERT INTO server_logs (
                event_id, account_id, server_id, occurred_at, level, logger, message
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (server_id, event_id) DO NOTHING",
        )
        .bind(entry.event_id)
        .bind(account_id)
        .bind(server_id)
        .bind(occurred_at)
        .bind(&entry.level)
        .bind(&entry.logger)
        .bind(&entry.message)
        .execute(&mut *transaction)
        .await?;
    }

    sqlx::query(
        "DELETE FROM server_logs
         WHERE server_id = $1
           AND (
               occurred_at < NOW() - INTERVAL '7 days'
               OR id IN (
                   SELECT id FROM server_logs
                   WHERE server_id = $1
                   ORDER BY id DESC
                   OFFSET 10000
               )
           )",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(true)
}

#[allow(clippy::too_many_lines)]
async fn create_server_command(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
    Json(request): Json<CreateServerCommandRequest>,
) -> Response {
    if !has_permission(&claims, "commands.execute") {
        return auth::forbidden();
    }
    let Ok(user_id) = actor_id(&claims) else {
        return auth::unauthorized();
    };
    let Some(command) = valid_server_command(&request.command) else {
        return ApiError::invalid_input().into_response();
    };

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "server command transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    // Serialize admission for this server so concurrent requests cannot exceed
    // the pending queue cap between counting and inserting.
    let online = sqlx::query_scalar::<_, bool>(
        "SELECT connection_state = 'online'
                AND last_seen_at >= NOW() - INTERVAL '45 seconds'
         FROM servers
         WHERE id = $1 AND account_id = $2
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_optional(&mut *transaction)
    .await;

    match online {
        Ok(Some(true)) => {}
        Ok(Some(false) | None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server command availability could not be checked");
            return ApiError::service_unavailable().into_response();
        }
    }

    let pending_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM server_commands
         WHERE account_id = $1 AND server_id = $2
           AND status IN ('queued', 'sent', 'running')
           AND expires_at > NOW()",
    )
    .bind(claims.account_id)
    .bind(server_id)
    .fetch_one(&mut *transaction)
    .await;

    match pending_count {
        Ok(count) if count < SERVER_COMMAND_MAX_PENDING => {}
        Ok(_) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server command queue capacity could not be checked");
            return ApiError::service_unavailable().into_response();
        }
    }

    match reserve_server_command_rate_limit(&mut transaction, claims.account_id, server_id, user_id)
        .await
    {
        Ok(true) => {}
        Ok(false) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server command rate limit reservation failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let command_id = Uuid::new_v4();
    let created = sqlx::query_as::<_, ServerCommand>(
        "INSERT INTO server_commands (id, account_id, server_id, created_by, command)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, command, status, result_message, result_output,
                   output_truncated, created_at, dispatched_at, started_at,
                   completed_at, expires_at",
    )
    .bind(command_id)
    .bind(claims.account_id)
    .bind(server_id)
    .bind(user_id)
    .bind(&command)
    .fetch_one(&mut *transaction)
    .await;

    let command = match created {
        Ok(command) => command,
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server command could not be queued");
            return ApiError::service_unavailable().into_response();
        }
    };

    if let Err(error) = sqlx::query(
        "DELETE FROM server_commands
         WHERE server_id = $1
           AND status IN ('succeeded', 'failed', 'expired', 'unknown')
           AND (
               created_at < NOW() - INTERVAL '7 days'
               OR id IN (
                   SELECT id FROM server_commands
                   WHERE server_id = $1
                     AND status IN ('succeeded', 'failed', 'expired', 'unknown')
                   ORDER BY created_at DESC
                   OFFSET 500
               )
           )",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, server_id = %server_id, "old server command history could not be pruned");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'server.command_queued', 'server_command', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(user_id)
    .bind(command_id.to_string())
    .bind(json!({"server_id": server_id, "command": command}))
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, command_id = %command_id, "server command audit event could not be written");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, command_id = %command_id, "server command transaction could not commit");
        return ApiError::service_unavailable().into_response();
    }

    (StatusCode::ACCEPTED, Json(command)).into_response()
}

async fn list_server_commands(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
) -> Response {
    if !has_permission(&claims, "commands.execute") {
        return auth::forbidden();
    }
    let commands = sqlx::query_as::<_, ServerCommand>(
        "SELECT c.id, c.command, c.status, c.result_message, c.result_output,
                c.output_truncated, c.created_at, c.dispatched_at, c.started_at,
                c.completed_at, c.expires_at
         FROM server_commands c
         JOIN servers s ON s.id = c.server_id
         WHERE c.server_id = $1 AND c.account_id = $2 AND s.account_id = $2
         ORDER BY c.created_at DESC
         LIMIT 50",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_all(&state.pool)
    .await;

    match commands {
        Ok(commands) => Json(commands).into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "server command history could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn get_server_command(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path((server_id, command_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if !has_permission(&claims, "commands.execute") {
        return auth::forbidden();
    }
    let command = sqlx::query_as::<_, ServerCommand>(
        "SELECT c.id, c.command, c.status, c.result_message, c.result_output,
                c.output_truncated, c.created_at, c.dispatched_at, c.started_at,
                c.completed_at, c.expires_at
         FROM server_commands c
         JOIN servers s ON s.id = c.server_id
         WHERE c.id = $1 AND c.server_id = $2
           AND c.account_id = $3 AND s.account_id = $3",
    )
    .bind(command_id)
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_optional(&state.pool)
    .await;

    match command {
        Ok(Some(command)) => Json(command).into_response(),
        Ok(None) => ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, command_id = %command_id, "server command could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

fn valid_moderation_request(
    request: &CreateModerationActionRequest,
) -> Option<(String, Option<String>, Option<DateTime<Utc>>)> {
    if !matches!(request.action.as_str(), "kick" | "ban" | "unban") {
        return None;
    }

    let reason = request.reason.as_deref().map(str::trim);
    if let Some(reason) = reason {
        if reason.chars().count() > 256 || reason.chars().any(char::is_control) {
            return None;
        }
        if reason.is_empty() && request.action != "unban" {
            return None;
        }
    } else if request.action != "unban" {
        return None;
    }

    if request.action != "ban" && request.expires_at.is_some() {
        return None;
    }
    if let Some(expires_at) = request.expires_at.as_ref() {
        let now = Utc::now();
        if expires_at <= &now || expires_at > &(now + chrono::Duration::days(3650)) {
            return None;
        }
    }

    Some((
        request.action.clone(),
        reason.filter(|value| !value.is_empty()).map(str::to_owned),
        request.expires_at,
    ))
}

async fn reserve_moderation_action_rate_limit(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    account_id: Uuid,
    server_id: Uuid,
    actor_user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "DELETE FROM moderation_action_rate_limits
         WHERE updated_at < NOW() - INTERVAL '1 day'",
    )
    .execute(&mut **transaction)
    .await?;

    let reserved = sqlx::query_scalar::<_, bool>(
        "INSERT INTO moderation_action_rate_limits
             (account_id, server_id, actor_user_id, window_started_at, request_count, updated_at)
         VALUES ($1, $2, $3, NOW(), 1, NOW())
         ON CONFLICT (account_id, server_id, actor_user_id) DO UPDATE SET
             window_started_at = CASE
                 WHEN moderation_action_rate_limits.window_started_at
                      <= NOW() - INTERVAL '1 minute'
                 THEN NOW()
                 ELSE moderation_action_rate_limits.window_started_at
             END,
             request_count = CASE
                 WHEN moderation_action_rate_limits.window_started_at
                      <= NOW() - INTERVAL '1 minute'
                 THEN 1
                 ELSE moderation_action_rate_limits.request_count + 1
             END,
             updated_at = NOW()
         WHERE moderation_action_rate_limits.window_started_at
                   <= NOW() - INTERVAL '1 minute'
            OR moderation_action_rate_limits.request_count < $4
         RETURNING TRUE",
    )
    .bind(account_id)
    .bind(server_id)
    .bind(actor_user_id)
    .bind(MODERATION_ACTION_MAX_PER_MINUTE)
    .fetch_optional(&mut **transaction)
    .await?;

    Ok(reserved.unwrap_or(false))
}

#[allow(clippy::too_many_lines)]
async fn create_moderation_action(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
    Json(request): Json<CreateModerationActionRequest>,
) -> Response {
    if !has_permission(&claims, "players.moderate") {
        return auth::forbidden();
    }
    let Ok(user_id) = actor_id(&claims) else {
        return auth::unauthorized();
    };
    let Some((action, reason, expires_at)) = valid_moderation_request(&request) else {
        return ApiError::invalid_input().into_response();
    };

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "moderation action transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let online = sqlx::query_scalar::<_, bool>(
        "SELECT connection_state = 'online'
                AND last_seen_at >= NOW() - INTERVAL '45 seconds'
         FROM servers
         WHERE id = $1 AND account_id = $2
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_optional(&mut *transaction)
    .await;

    match online {
        Ok(Some(true)) => {}
        Ok(Some(false) | None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "moderation server availability could not be checked");
            return ApiError::service_unavailable().into_response();
        }
    }

    let pending_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM moderation_actions
         WHERE account_id = $1 AND server_id = $2
           AND status IN ('queued', 'sent', 'running')
           AND delivery_expires_at > NOW()",
    )
    .bind(claims.account_id)
    .bind(server_id)
    .fetch_one(&mut *transaction)
    .await;

    match pending_count {
        Ok(count) if count < MODERATION_ACTION_MAX_PENDING => {}
        Ok(_) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "moderation queue capacity could not be checked");
            return ApiError::service_unavailable().into_response();
        }
    }

    match reserve_moderation_action_rate_limit(
        &mut transaction,
        claims.account_id,
        server_id,
        user_id,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "moderation rate limit reservation failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let action_id = Uuid::new_v4();
    let created = sqlx::query_as::<_, ModerationAction>(
        "INSERT INTO moderation_actions
         (id, account_id, server_id, actor_user_id, player_uuid, action, reason, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, player_uuid, action, reason, expires_at, status,
                   result_code, result_message, delivery_attempts, created_at,
                   delivery_expires_at, dispatched_at, started_at, completed_at",
    )
    .bind(action_id)
    .bind(claims.account_id)
    .bind(server_id)
    .bind(user_id)
    .bind(request.player_uuid)
    .bind(&action)
    .bind(&reason)
    .bind(expires_at)
    .fetch_one(&mut *transaction)
    .await;

    let action_record = match created {
        Ok(action_record) => action_record,
        Err(error) => {
            tracing::error!(error = %error, action_id = %action_id, "moderation action could not be inserted");
            return ApiError::service_unavailable().into_response();
        }
    };

    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'player.moderation.requested', 'moderation_action', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(user_id)
    .bind(action_id.to_string())
    .bind(json!({
        "server_id": server_id,
        "player_uuid": request.player_uuid,
        "action": action,
        "reason": reason,
        "expires_at": expires_at
    }))
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, action_id = %action_id, "moderation request audit event could not be written");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, action_id = %action_id, "moderation action transaction could not commit");
        return ApiError::service_unavailable().into_response();
    }

    (StatusCode::ACCEPTED, Json(action_record)).into_response()
}

async fn list_moderation_actions(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
    Query(query): Query<ModerationActionsQuery>,
) -> Response {
    if !has_permission(&claims, "moderation.read") {
        return auth::forbidden();
    }
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return ApiError::invalid_input().into_response();
    }

    let actions = sqlx::query_as::<_, ModerationAction>(
        "SELECT a.id, a.player_uuid, a.action, a.reason, a.expires_at, a.status,
                a.result_code, a.result_message, a.delivery_attempts, a.created_at,
                a.delivery_expires_at, a.dispatched_at, a.started_at, a.completed_at
         FROM moderation_actions a
         JOIN servers s ON s.id = a.server_id AND s.account_id = a.account_id
         WHERE a.server_id = $1 AND a.account_id = $2
         ORDER BY a.created_at DESC, a.id DESC
         LIMIT $3",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await;

    match actions {
        Ok(actions) => Json(actions).into_response(),
        Err(error) => {
            tracing::error!(error = %error, server_id = %server_id, "moderation history could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn get_moderation_action(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path((server_id, action_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if !has_permission(&claims, "moderation.read") {
        return auth::forbidden();
    }

    let action = sqlx::query_as::<_, ModerationAction>(
        "SELECT a.id, a.player_uuid, a.action, a.reason, a.expires_at, a.status,
                a.result_code, a.result_message, a.delivery_attempts, a.created_at,
                a.delivery_expires_at, a.dispatched_at, a.started_at, a.completed_at
         FROM moderation_actions a
         JOIN servers s ON s.id = a.server_id AND s.account_id = a.account_id
         WHERE a.id = $1 AND a.server_id = $2 AND a.account_id = $3",
    )
    .bind(action_id)
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_optional(&state.pool)
    .await;

    match action {
        Ok(Some(action)) => Json(action).into_response(),
        Ok(None) => ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, action_id = %action_id, "moderation action could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

fn has_permission(claims: &AuthClaims, permission: &str) -> bool {
    claims.has_permission(permission)
}

fn actor_id(claims: &AuthClaims) -> Result<Uuid, Response> {
    Uuid::parse_str(&claims.sub).map_err(|_| auth::unauthorized())
}

fn valid_server_name(name: &str) -> Option<String> {
    let normalized = name.trim();
    if normalized.is_empty()
        || normalized.chars().count() > 64
        || normalized.chars().any(char::is_control)
    {
        return None;
    }
    Some(normalized.to_owned())
}

fn new_secret() -> String {
    let mut bytes = [0_u8; 32];
    let mut rng = OsRng;
    rng.try_fill_bytes(&mut bytes)
        .expect("operating system cryptographic random number generator unavailable");
    let mut encoded = String::with_capacity(64);
    for byte in bytes {
        encoded.push(char::from(SECRET_HEX[usize::from(byte >> 4)]));
        encoded.push(char::from(SECRET_HEX[usize::from(byte & 0x0f)]));
    }
    encoded
}

fn hash_secret(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

async fn create_pairing_token(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    account_id: Uuid,
    server_id: Uuid,
    created_by: Uuid,
) -> Result<(String, DateTime<Utc>), sqlx::Error> {
    sqlx::query(
        "UPDATE server_pairing_tokens
         SET consumed_at = NOW()
         WHERE server_id = $1 AND consumed_at IS NULL",
    )
    .bind(server_id)
    .execute(&mut **transaction)
    .await?;

    let token = new_secret();
    let expires_at = Utc::now() + chrono::Duration::minutes(PAIRING_TOKEN_TTL_MINUTES);
    sqlx::query(
        "INSERT INTO server_pairing_tokens
         (id, account_id, server_id, token_hash, created_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::new_v4())
    .bind(account_id)
    .bind(server_id)
    .bind(hash_secret(&token))
    .bind(created_by)
    .bind(expires_at)
    .execute(&mut **transaction)
    .await?;

    Ok((token, expires_at))
}

#[allow(clippy::too_many_lines)]
async fn create_server(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Json(request): Json<CreateServerRequest>,
) -> Response {
    if !has_permission(&claims, "servers.manage") {
        return auth::forbidden();
    }
    let Ok(user_id) = actor_id(&claims) else {
        return auth::unauthorized();
    };
    let Some(name) = valid_server_name(&request.name) else {
        return ApiError::invalid_input().into_response();
    };

    let server_id = Uuid::new_v4();
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "server creation transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    if let Err(error) = sqlx::query(
        "INSERT INTO servers (id, account_id, name, connection_state)
         VALUES ($1, $2, $3, 'offline')",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .bind(&name)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "server record could not be created");
        return ApiError::service_unavailable().into_response();
    }

    let (pairing_token, pairing_expires_at) =
        match create_pairing_token(&mut transaction, claims.account_id, server_id, user_id).await {
            Ok(result) => result,
            Err(error) => {
                tracing::error!(error = %error, "server pairing token could not be created");
                return ApiError::service_unavailable().into_response();
            }
        };

    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'server.created', 'server', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(user_id)
    .bind(server_id.to_string())
    .bind(json!({"name": name}))
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "server creation audit event could not be written");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "server creation transaction could not commit");
        return ApiError::service_unavailable().into_response();
    }

    (
        StatusCode::CREATED,
        Json(CreateServerResponse {
            id: server_id,
            name,
            connection_state: "offline",
            pairing_token,
            pairing_expires_at,
        }),
    )
        .into_response()
}

async fn list_servers(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
) -> Response {
    if !has_permission(&claims, "servers.read") {
        return auth::forbidden();
    }

    let servers = sqlx::query_as::<_, ServerListItem>(
        "SELECT s.id, s.name,
                CASE
                    WHEN s.connection_state = 'online'
                     AND s.last_seen_at < NOW() - INTERVAL '45 seconds'
                    THEN 'stale'
                    ELSE s.connection_state
                END AS connection_state,
                s.created_at, s.last_seen_at, s.agent_version, s.paper_version,
                s.minecraft_version, s.java_version, s.protocol_version,
                a.capabilities, a.current_status
         FROM servers s
         LEFT JOIN server_agent_state a ON a.server_id = s.id         WHERE s.account_id = $1
         ORDER BY s.created_at DESC, s.id DESC",
    )
    .bind(claims.account_id)
    .fetch_all(&state.pool)
    .await;

    match servers {
        Ok(servers) => Json(servers).into_response(),
        Err(error) => {
            tracing::error!(error = %error, "account servers could not be loaded");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn regenerate_pairing_token(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
) -> Response {
    if !has_permission(&claims, "servers.manage") {
        return auth::forbidden();
    }
    let Ok(user_id) = actor_id(&claims) else {
        return auth::unauthorized();
    };

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "pairing token transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM servers WHERE id = $1 AND account_id = $2)",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .fetch_one(&mut *transaction)
    .await;
    match exists {
        Ok(true) => {}
        Ok(false) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "server ownership could not be checked");
            return ApiError::service_unavailable().into_response();
        }
    }

    let (pairing_token, expires_at) =
        match create_pairing_token(&mut transaction, claims.account_id, server_id, user_id).await {
            Ok(result) => result,
            Err(error) => {
                tracing::error!(error = %error, "pairing token could not be generated");
                return ApiError::service_unavailable().into_response();
            }
        };

    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'server.pairing_token_created', 'server', $4, '{}'::jsonb)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(user_id)
    .bind(server_id.to_string())
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "pairing token audit event could not be written");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "pairing token transaction could not commit");
        return ApiError::service_unavailable().into_response();
    }

    Json(PairingTokenResponse {
        pairing_token,
        expires_at,
    })
    .into_response()
}

async fn disconnect_agent(
    State(state): State<AgentState>,
    axum::Extension(claims): axum::Extension<AuthClaims>,
    Path(server_id): Path<Uuid>,
) -> Response {
    if !has_permission(&claims, "servers.manage") {
        return auth::forbidden();
    }
    let Ok(user_id) = actor_id(&claims) else {
        return auth::unauthorized();
    };

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "agent disconnect transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let result = sqlx::query(
        "UPDATE server_agent_credentials c
         SET revoked_at = NOW()
         FROM servers s
         WHERE c.server_id = s.id AND s.id = $1 AND s.account_id = $2
           AND c.revoked_at IS NULL",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .execute(&mut *transaction)
    .await;
    if let Err(error) = result {
        tracing::error!(error = %error, "agent credentials could not be revoked");
        return ApiError::service_unavailable().into_response();
    }

    let server = sqlx::query(
        "UPDATE servers SET connection_state = 'offline', agent_connection_id = NULL
         WHERE id = $1 AND account_id = $2",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .execute(&mut *transaction)
    .await;
    match server {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "server connection state could not be updated");
            return ApiError::service_unavailable().into_response();
        }
    }

    if let Err(error) = sqlx::query(
        "UPDATE server_players SET online = FALSE, updated_at = NOW()
         WHERE server_id = $1 AND account_id = $2 AND online = TRUE",
    )
    .bind(server_id)
    .bind(claims.account_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "server players could not be marked offline after credential revocation");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = sqlx::query(
        "UPDATE server_pairing_tokens
         SET consumed_at = NOW()
         WHERE server_id = $1 AND consumed_at IS NULL",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "pending server pairing tokens could not be invalidated");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'server.agent_disconnected', 'server', $4, '{}'::jsonb)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(user_id)
    .bind(server_id.to_string())
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "agent disconnect audit event could not be written");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "agent disconnect transaction could not commit");
        return ApiError::service_unavailable().into_response();
    }

    StatusCode::NO_CONTENT.into_response()
}

#[allow(clippy::too_many_lines)]
async fn pair_agent(State(state): State<AgentState>, Json(request): Json<PairRequest>) -> Response {
    if request.pairing_token.len() != 64
        || !request
            .pairing_token
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return ApiError::invalid_or_expired_token().into_response();
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "agent pairing transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let pairing = sqlx::query_as::<_, (Uuid, Uuid, Uuid, Uuid)>(
        "SELECT id, account_id, server_id, created_by
         FROM server_pairing_tokens
         WHERE token_hash = $1 AND consumed_at IS NULL AND expires_at > NOW()
         FOR UPDATE",
    )
    .bind(hash_secret(&request.pairing_token))
    .fetch_optional(&mut *transaction)
    .await;

    let Some((pairing_id, account_id, server_id, created_by)) = (match pairing {
        Ok(pairing) => pairing,
        Err(error) => {
            tracing::error!(error = %error, "agent pairing token lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }) else {
        return ApiError::invalid_or_expired_token().into_response();
    };

    if let Err(error) = sqlx::query(
        "UPDATE server_pairing_tokens SET consumed_at = NOW()
         WHERE id = $1 AND consumed_at IS NULL",
    )
    .bind(pairing_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "agent pairing token could not be consumed");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = sqlx::query(
        "UPDATE server_agent_credentials SET revoked_at = NOW()
         WHERE server_id = $1 AND revoked_at IS NULL",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "previous agent credentials could not be revoked");
        return ApiError::service_unavailable().into_response();
    }

    let credential = new_secret();
    if let Err(error) = sqlx::query(
        "INSERT INTO server_agent_credentials (id, server_id, token_hash)
         VALUES ($1, $2, $3)",
    )
    .bind(Uuid::new_v4())
    .bind(server_id)
    .bind(hash_secret(&credential))
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "agent credential could not be created");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'server.agent_paired', 'server', $4, '{}'::jsonb)",
    )
    .bind(Uuid::new_v4())
    .bind(account_id)
    .bind(created_by)
    .bind(server_id.to_string())
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "agent pairing audit event could not be written");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = sqlx::query(
        "UPDATE servers SET connection_state = 'offline', agent_connection_id = NULL
         WHERE id = $1",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "server connection state could not be reset");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "agent pairing transaction could not commit");
        return ApiError::service_unavailable().into_response();
    }

    Json(PairResponse {
        server_id,
        credential,
        protocol_version: PROTOCOL_VERSION,
    })
    .into_response()
}

fn bearer_credential(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let credential = value.strip_prefix("Bearer ")?;
    if credential.len() != 64 || !credential.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(credential)
}

async fn connect_agent(
    State(state): State<AgentState>,
    headers: HeaderMap,
    websocket: WebSocketUpgrade,
) -> Response {
    let Some(credential) = bearer_credential(&headers) else {
        return auth::unauthorized();
    };

    let server_id = sqlx::query_scalar::<_, Uuid>(
        "UPDATE server_agent_credentials SET last_used_at = NOW()
         WHERE token_hash = $1 AND revoked_at IS NULL
         RETURNING server_id",
    )
    .bind(hash_secret(credential))
    .fetch_optional(&state.pool)
    .await;

    let Ok(Some(server_id)) = server_id else {
        return auth::unauthorized();
    };

    let connection_id = Uuid::new_v4();
    let activated = sqlx::query(
        "UPDATE servers SET connection_state = 'reconnecting',
             agent_connection_id = $2, last_seen_at = NOW(),
             last_player_snapshot_at = NULL, last_player_snapshot_id = NULL
         WHERE id = $1
           AND EXISTS (
               SELECT 1 FROM server_agent_credentials
               WHERE server_id = $1 AND token_hash = $3 AND revoked_at IS NULL
           )",
    )
    .bind(server_id)
    .bind(connection_id)
    .bind(hash_secret(credential))
    .execute(&state.pool)
    .await;

    match activated {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => return auth::unauthorized(),
        Err(error) => {
            tracing::error!(error = %error, "agent connection could not be activated");
            return ApiError::service_unavailable().into_response();
        }
    }

    let upgrade_state = state.clone();
    let failed_upgrade_pool = state.pool.clone();

    websocket
        .max_message_size(MAX_AGENT_MESSAGE_BYTES)
        .max_frame_size(MAX_AGENT_MESSAGE_BYTES)
        .on_failed_upgrade(move |_| {
            tracing::warn!(server_id = %server_id, "agent WebSocket upgrade failed");
            tokio::spawn(async move {
                if let Err(error) = sqlx::query(
                    "UPDATE servers
                     SET connection_state = 'offline', agent_connection_id = NULL
                     WHERE id = $1 AND agent_connection_id = $2",
                )
                .bind(server_id)
                .bind(connection_id)
                .execute(&failed_upgrade_pool)
                .await
                {
                    tracing::error!(error = %error, server_id = %server_id, "failed WebSocket upgrade state could not be reset");
                }
            });
        })
        .on_upgrade(move |socket| agent_socket(socket, upgrade_state, server_id, connection_id))
}

#[derive(Deserialize)]
struct AgentEnvelope {
    protocol_version: u16,
    message_id: Uuid,
    message_type: String,
    payload: Value,
}

fn parse_agent_envelope(text: &str) -> Option<AgentEnvelope> {
    if text.len() > MAX_AGENT_MESSAGE_BYTES {
        return None;
    }
    let envelope = serde_json::from_str::<AgentEnvelope>(text).ok()?;
    (envelope.protocol_version == PROTOCOL_VERSION).then_some(envelope)
}

#[derive(Serialize)]
struct AgentOutbound<'a> {
    protocol_version: u16,
    message_id: Uuid,
    message_type: &'a str,
    correlation_id: Option<Uuid>,
    payload: Value,
}

#[derive(Deserialize, Clone)]
struct AgentHello {
    plugin_version: String,
    paper_version: String,
    minecraft_version: String,
    java_version: String,
    capabilities: Vec<String>,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
struct ServerStatus {
    online_players: u32,
    max_players: u32,
    tps: Option<f64>,
    mspt: Option<f64>,
    memory_used_bytes: Option<u64>,
    memory_max_bytes: Option<u64>,
    uptime_seconds: Option<u64>,
}

fn valid_hello(hello: &AgentHello) -> bool {
    !hello.plugin_version.trim().is_empty()
        && hello.plugin_version.len() <= 64
        && !hello.paper_version.trim().is_empty()
        && hello.paper_version.len() <= 128
        && !hello.minecraft_version.trim().is_empty()
        && hello.minecraft_version.len() <= 64
        && !hello.java_version.trim().is_empty()
        && hello.java_version.len() <= 64
        && hello.capabilities.len() <= 32
        && hello
            .capabilities
            .iter()
            .all(|capability| !capability.trim().is_empty() && capability.len() <= 64)
}

fn valid_status(status: &ServerStatus) -> bool {
    status.max_players <= 100_000
        && status.online_players <= status.max_players
        && status
            .tps
            .is_none_or(|value| value.is_finite() && (0.0..=20.0).contains(&value))
        && status
            .mspt
            .is_none_or(|value| value.is_finite() && (0.0..=10_000.0).contains(&value))
        && status
            .memory_used_bytes
            .zip(status.memory_max_bytes)
            .is_none_or(|(used, maximum)| used <= maximum)
}

async fn mark_agent_seen(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE servers SET connection_state = 'online', last_seen_at = NOW()
         WHERE id = $1 AND agent_connection_id = $2
           AND EXISTS (
               SELECT 1 FROM server_agent_credentials
               WHERE server_id = $1 AND revoked_at IS NULL
           )",
    )
    .bind(server_id)
    .bind(connection_id)
    .execute(&state.pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

async fn save_agent_hello(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    hello: &AgentHello,
) -> Result<bool, sqlx::Error> {
    let mut transaction = state.pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE servers SET connection_state = 'online', last_seen_at = NOW(),
             agent_version = $3, paper_version = $4, minecraft_version = $5,
             java_version = $6, protocol_version = $7
         WHERE id = $1 AND agent_connection_id = $2
           AND EXISTS (
               SELECT 1 FROM server_agent_credentials
               WHERE server_id = $1 AND revoked_at IS NULL
           )",
    )
    .bind(server_id)
    .bind(connection_id)
    .bind(&hello.plugin_version)
    .bind(&hello.paper_version)
    .bind(&hello.minecraft_version)
    .bind(&hello.java_version)
    .bind(i32::from(PROTOCOL_VERSION))
    .execute(&mut *transaction)
    .await?;

    if updated.rows_affected() != 1 {
        return Ok(false);
    }

    sqlx::query(
        "INSERT INTO server_agent_state (server_id, capabilities)
         VALUES ($1, $2)
         ON CONFLICT (server_id) DO UPDATE
         SET capabilities = EXCLUDED.capabilities, updated_at = NOW()",
    )
    .bind(server_id)
    .bind(SqlJson(json!(hello.capabilities)))
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(true)
}

async fn save_agent_status(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    status: &ServerStatus,
) -> Result<bool, sqlx::Error> {
    let mut transaction = state.pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE servers SET connection_state = 'online', last_seen_at = NOW()
         WHERE id = $1 AND agent_connection_id = $2
           AND EXISTS (
               SELECT 1 FROM server_agent_credentials
               WHERE server_id = $1 AND revoked_at IS NULL
           )",
    )
    .bind(server_id)
    .bind(connection_id)
    .execute(&mut *transaction)
    .await?;

    if updated.rows_affected() != 1 {
        return Ok(false);
    }

    sqlx::query(
        "INSERT INTO server_agent_state (server_id, current_status)
         VALUES ($1, $2)
         ON CONFLICT (server_id) DO UPDATE
         SET current_status = EXCLUDED.current_status, updated_at = NOW()",
    )
    .bind(server_id)
    .bind(SqlJson(json!(status)))
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        "INSERT INTO server_metric_samples
         (server_id, online_players, max_players, tps, mspt,
          memory_used_bytes, memory_max_bytes, uptime_seconds)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(server_id)
    .bind(i32::try_from(status.online_players).expect("validated player count fits i32"))
    .bind(i32::try_from(status.max_players).expect("validated player limit fits i32"))
    .bind(status.tps)
    .bind(status.mspt)
    .bind(
        status
            .memory_used_bytes
            .and_then(|value| i64::try_from(value).ok()),
    )
    .bind(
        status
            .memory_max_bytes
            .and_then(|value| i64::try_from(value).ok()),
    )
    .bind(
        status
            .uptime_seconds
            .and_then(|value| i64::try_from(value).ok()),
    )
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        "DELETE FROM server_metric_samples
         WHERE server_id = $1 AND recorded_at < NOW() - INTERVAL '30 days'",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(true)
}

async fn lock_active_agent_connection(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    server_id: Uuid,
    connection_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let active_connection = sqlx::query_scalar::<_, Uuid>(
        "SELECT agent_connection_id FROM servers
         WHERE id = $1 AND agent_connection_id = $2 AND connection_state = 'online'
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(active_connection.is_some())
}

async fn dispatch_pending_commands(
    state: &AgentState,
    socket: &mut WebSocket,
    server_id: Uuid,
    connection_id: Uuid,
) -> Result<(), String> {
    let mut transaction = state
        .pool
        .begin()
        .await
        .map_err(|error| error.to_string())?;

    let active_connection = lock_active_agent_connection(
        &mut transaction,
        server_id,
        connection_id,
    )
    .await
    .map_err(|error| error.to_string())?;

    if !active_connection {
        transaction
            .commit()
            .await
            .map_err(|error| error.to_string())?;
        return Ok(());
    }

    sqlx::query(
        "UPDATE server_commands SET status = 'expired',
             result_message = 'Command expired before delivery.', completed_at = NOW()
         WHERE server_id = $1 AND status = 'queued' AND expires_at <= NOW()",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await
    .map_err(|error| error.to_string())?;

    sqlx::query(
        "UPDATE server_commands SET status = 'unknown',
             result_message = 'Execution result was not received before the command deadline.',
             completed_at = NOW()
         WHERE server_id = $1 AND status IN ('sent', 'running') AND expires_at <= NOW()",
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await
    .map_err(|error| error.to_string())?;

    let commands = sqlx::query_as::<_, PendingCommand>(
        "SELECT id, command FROM server_commands
         WHERE server_id = $1 AND status IN ('queued', 'sent', 'running')
           AND expires_at > NOW()
           AND (last_delivery_at IS NULL OR last_delivery_at < NOW() - INTERVAL '10 seconds')
           AND EXISTS (
               SELECT 1 FROM servers
               WHERE id = $1 AND agent_connection_id = $2 AND connection_state = 'online'
           )
         ORDER BY created_at LIMIT 10 FOR UPDATE SKIP LOCKED",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| error.to_string())?;

    for command in &commands {
        sqlx::query(
            "UPDATE server_commands
             SET status = CASE WHEN status = 'queued' THEN 'sent' ELSE status END,
                 dispatched_at = COALESCE(dispatched_at, NOW()),
                 last_delivery_at = NOW(),
                 delivery_attempts = delivery_attempts + 1
             WHERE id = $1 AND status IN ('queued', 'sent', 'running')",
        )
        .bind(command.id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| error.to_string())?;
    }

    let send_deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    for command in commands {
        tokio::time::timeout_at(
            send_deadline,
            send_agent_message(
                socket,
                "command.execute",
                Some(command.id),
                json!({"command_id": command.id, "command": command.command}),
            ),
        )
        .await
        .map_err(|_| "agent command dispatch timed out".to_owned())??;
    }

    transaction
        .commit()
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
async fn dispatch_pending_moderation_actions(
    state: &AgentState,
    socket: &mut WebSocket,
    server_id: Uuid,
    connection_id: Uuid,
) -> Result<(), String> {
    let mut transaction = state
        .pool
        .begin()
        .await
        .map_err(|error| error.to_string())?;

    let active_connection = lock_active_agent_connection(
        &mut transaction,
        server_id,
        connection_id,
    )
    .await
    .map_err(|error| error.to_string())?;

    if !active_connection {
        transaction
            .commit()
            .await
            .map_err(|error| error.to_string())?;
        return Ok(());
    }

    let expired = sqlx::query_as::<_, (Uuid, Uuid, Uuid, Uuid, String)>(
        "UPDATE moderation_actions
         SET status = 'expired', result_code = 'delivery_expired',
             result_message = 'Moderation action expired before delivery.',
             completed_at = NOW()
         WHERE server_id = $1 AND status = 'queued' AND delivery_expires_at <= NOW()
         RETURNING id, account_id, actor_user_id, player_uuid, action",
    )
    .bind(server_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| error.to_string())?;
    for (id, account_id, actor_user_id, player_uuid, action) in expired {
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             VALUES ($1, $2, $3, 'player.moderation.expired', 'moderation_action', $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(account_id)
        .bind(actor_user_id)
        .bind(id.to_string())
        .bind(json!({"server_id": server_id, "player_uuid": player_uuid, "action": action}))
        .execute(&mut *transaction)
        .await
        .map_err(|error| error.to_string())?;
    }

    let unknown = sqlx::query_as::<_, (Uuid, Uuid, Uuid, Uuid, String)>(
        "UPDATE moderation_actions
         SET status = 'unknown', result_code = 'delivery_timeout',
             result_message = 'Execution outcome was not received before the delivery deadline.',
             completed_at = NOW()
         WHERE server_id = $1 AND status IN ('sent', 'running')
           AND delivery_expires_at <= NOW()
         RETURNING id, account_id, actor_user_id, player_uuid, action",
    )
    .bind(server_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| error.to_string())?;
    for (id, account_id, actor_user_id, player_uuid, action) in unknown {
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             VALUES ($1, $2, $3, 'player.moderation.unknown', 'moderation_action', $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(account_id)
        .bind(actor_user_id)
        .bind(id.to_string())
        .bind(json!({"server_id": server_id, "player_uuid": player_uuid, "action": action}))
        .execute(&mut *transaction)
        .await
        .map_err(|error| error.to_string())?;
    }

    let actions = sqlx::query_as::<_, PendingModerationAction>(
        "SELECT id, player_uuid, action, reason, expires_at, delivery_expires_at
         FROM moderation_actions
         WHERE server_id = $1 AND status IN ('queued', 'sent', 'running')
           AND delivery_expires_at > NOW()
           AND (last_delivery_at IS NULL OR last_delivery_at < NOW() - INTERVAL '10 seconds')
           AND EXISTS (
               SELECT 1 FROM servers
               WHERE id = $1 AND agent_connection_id = $2 AND connection_state = 'online'
           )
         ORDER BY created_at, id
         LIMIT 10 FOR UPDATE SKIP LOCKED",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| error.to_string())?;

    for action in &actions {
        sqlx::query(
            "UPDATE moderation_actions
             SET status = CASE WHEN status = 'queued' THEN 'sent' ELSE status END,
                 dispatched_at = COALESCE(dispatched_at, NOW()),
                 last_delivery_at = NOW(),
                 delivery_attempts = delivery_attempts + 1
             WHERE id = $1 AND status IN ('queued', 'sent', 'running')",
        )
        .bind(action.id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| error.to_string())?;
    }

    let send_deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    for action in actions {
        tokio::time::timeout_at(
            send_deadline,
            send_agent_message(
                socket,
                "player.moderation.execute",
                Some(action.id),
                json!({
                    "action_id": action.id,
                    "action": action.action,
                    "player_uuid": action.player_uuid,
                    "reason": action.reason,
                    "issued_at": Utc::now(),
                    "expires_at": action.expires_at,
                    "delivery_expires_at": action.delivery_expires_at
                }),
            ),
        )
        .await
        .map_err(|_| "moderation action dispatch timed out".to_owned())??;
    }

    transaction
        .commit()
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

async fn save_agent_moderation_ack(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    action_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let mut transaction = state.pool.begin().await?;
    let active = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM servers
         WHERE id = $1 AND agent_connection_id = $2
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_optional(&mut *transaction)
    .await?;
    if active.is_none() {
        return Ok(false);
    }

    sqlx::query(
        "UPDATE moderation_actions
         SET status = CASE WHEN status = 'sent' THEN 'running' ELSE status END,
             started_at = COALESCE(started_at, NOW())
         WHERE id = $1 AND server_id = $2 AND status IN ('sent', 'running')",
    )
    .bind(action_id)
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
async fn save_agent_moderation_result(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    action_id: Uuid,
    success: bool,
    outcome_unknown: bool,
    result_code: &str,
    message: &str,
) -> Result<bool, sqlx::Error> {
    let mut transaction = state.pool.begin().await?;
    let active = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM servers
         WHERE id = $1 AND agent_connection_id = $2
         FOR UPDATE",
    )
    .bind(server_id)
    .bind(connection_id)
    .fetch_optional(&mut *transaction)
    .await?;
    if active.is_none() {
        return Ok(false);
    }

    let action = sqlx::query_as::<_, (Uuid, Uuid, String, Uuid, String)>(
        "SELECT account_id, actor_user_id, status, player_uuid, action
         FROM moderation_actions
         WHERE id = $1 AND server_id = $2
         FOR UPDATE",
    )
    .bind(action_id)
    .bind(server_id)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((account_id, actor_user_id, status, player_uuid, action_type)) = action else {
        return Ok(false);
    };
    if matches!(
        status.as_str(),
        "succeeded" | "failed" | "expired" | "unknown"
    ) {
        transaction.commit().await?;
        return Ok(true);
    }

    let final_status = if outcome_unknown {
        "unknown"
    } else if success {
        "succeeded"
    } else {
        "failed"
    };
    sqlx::query(
        "UPDATE moderation_actions
         SET status = $3, result_code = $4, result_message = NULLIF($5, ''),
             started_at = COALESCE(started_at, NOW()), completed_at = NOW()
         WHERE id = $1 AND server_id = $2",
    )
    .bind(action_id)
    .bind(server_id)
    .bind(final_status)
    .bind(result_code)
    .bind(message)
    .execute(&mut *transaction)
    .await?;

    let audit_action = match final_status {
        "succeeded" => "player.moderation.completed",
        "failed" => "player.moderation.failed",
        _ => "player.moderation.unknown",
    };
    sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, $4, 'moderation_action', $5, $6)",
    )
    .bind(Uuid::new_v4())
    .bind(account_id)
    .bind(actor_user_id)
    .bind(audit_action)
    .bind(action_id.to_string())
    .bind(json!({
        "server_id": server_id,
        "player_uuid": player_uuid,
        "action": action_type,
        "status": final_status,
        "result_code": result_code,
        "message": message
    }))
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(true)
}

async fn save_agent_command_ack(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    command_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE server_commands
         SET status = CASE WHEN status = 'sent' THEN 'running' ELSE status END,
             started_at = COALESCE(started_at, NOW())
         WHERE id = $1 AND server_id = $2
           AND status IN ('sent', 'running')
           AND EXISTS (
               SELECT 1 FROM servers
               WHERE id = $2 AND agent_connection_id = $3
           )",
    )
    .bind(command_id)
    .bind(server_id)
    .bind(connection_id)
    .execute(&state.pool)
    .await?;
    Ok(updated.rows_affected() == 1)
}

#[allow(clippy::too_many_arguments)]
async fn save_agent_command_result(
    state: &AgentState,
    server_id: Uuid,
    connection_id: Uuid,
    command_id: Uuid,
    success: bool,
    outcome_unknown: bool,
    message: &str,
    output: &str,
    output_truncated: bool,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE server_commands
         SET status = CASE
                 WHEN status IN ('succeeded', 'failed') THEN status
                 WHEN $5 THEN 'unknown'
                 WHEN $3 THEN 'succeeded'
                 ELSE 'failed'
             END,
             result_message = $4, result_output = NULLIF($6, ''),
             output_truncated = $7,
             completed_at = COALESCE(completed_at, NOW())
         WHERE id = $1 AND server_id = $2
           AND (status IN ('sent', 'running')
                OR (status = 'unknown' AND NOT $5))
           AND EXISTS (
               SELECT 1 FROM servers
               WHERE id = $2 AND agent_connection_id = $8
           )",
    )
    .bind(command_id)
    .bind(server_id)
    .bind(success)
    .bind(message)
    .bind(outcome_unknown)
    .bind(output)
    .bind(output_truncated)
    .bind(connection_id)
    .execute(&state.pool)
    .await?;
    Ok(updated.rows_affected() == 1)
}

async fn send_agent_message(
    socket: &mut WebSocket,
    message_type: &str,
    correlation_id: Option<Uuid>,
    payload: Value,
) -> Result<(), String> {
    let message = AgentOutbound {
        protocol_version: PROTOCOL_VERSION,
        message_id: Uuid::new_v4(),
        message_type,
        correlation_id,
        payload,
    };
    let text = serde_json::to_string(&message).map_err(|error| error.to_string())?;
    socket
        .send(Message::Text(text.into()))
        .await
        .map_err(|error| error.to_string())
}

#[allow(clippy::too_many_lines)]
async fn agent_socket(
    mut socket: WebSocket,
    state: AgentState,
    server_id: Uuid,
    connection_id: Uuid,
) {
    let mut hello_received = false;

    loop {
        let incoming = tokio::time::timeout(
            Duration::from_secs(HEARTBEAT_TIMEOUT_SECONDS),
            socket.recv(),
        )
        .await;

        let message = match incoming {
            Ok(Some(message)) => message,
            Ok(None) => break,
            Err(_) => {
                tracing::warn!(server_id = %server_id, "agent heartbeat timed out");
                if let Err(error) = sqlx::query(
                    "UPDATE servers SET connection_state = 'stale'
                     WHERE id = $1 AND agent_connection_id = $2",
                )
                .bind(server_id)
                .bind(connection_id)
                .execute(&state.pool)
                .await
                {
                    tracing::warn!(error = %error, server_id = %server_id, "agent stale state could not be saved");
                }
                if let Err(error) = sqlx::query(
                    "UPDATE server_players SET online = FALSE, updated_at = NOW()
                     WHERE server_id = $1 AND connection_id = $2 AND online = TRUE",
                )
                .bind(server_id)
                .bind(connection_id)
                .execute(&state.pool)
                .await
                {
                    tracing::warn!(error = %error, server_id = %server_id, "stale server players could not be marked offline");
                }
                break;
            }
        };

        match message {
            Ok(Message::Text(text)) => {
                if text.len() > MAX_AGENT_MESSAGE_BYTES {
                    break;
                }
                let Some(envelope) = parse_agent_envelope(&text) else {
                    break;
                };

                if !hello_received {
                    if envelope.message_type != "hello" {
                        break;
                    }
                    let hello = match serde_json::from_value::<AgentHello>(envelope.payload) {
                        Ok(hello) if valid_hello(&hello) => hello,
                        _ => break,
                    };
                    match save_agent_hello(&state, server_id, connection_id, &hello).await {
                        Ok(true) => {}
                        Ok(false) => break,
                        Err(error) => {
                            tracing::error!(error = %error, server_id = %server_id, "agent handshake metadata could not be saved");
                            break;
                        }
                    }
                    hello_received = true;
                    if send_agent_message(
                        &mut socket,
                        "welcome",
                        Some(envelope.message_id),
                        json!({"server_id": server_id, "heartbeat_interval_seconds": 15}),
                    )
                    .await
                    .is_err()
                    {
                        break;
                    }
                    tracing::info!(server_id = %server_id, "Paper agent connected");
                    continue;
                }

                match envelope.message_type.as_str() {
                    "heartbeat" => {
                        match mark_agent_seen(&state, server_id, connection_id).await {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, server_id = %server_id, "agent heartbeat update failed");
                                break;
                            }
                        }
                        if send_agent_message(
                            &mut socket,
                            "heartbeat.ack",
                            Some(envelope.message_id),
                            json!({}),
                        )
                        .await
                        .is_err()
                        {
                            break;
                        }
                        if let Err(error) =
                            dispatch_pending_commands(&state, &mut socket, server_id, connection_id)
                                .await
                        {
                            tracing::error!(error = %error, server_id = %server_id, "queued server commands could not be dispatched");
                            break;
                        }
                        if let Err(error) = dispatch_pending_moderation_actions(
                            &state,
                            &mut socket,
                            server_id,
                            connection_id,
                        )
                        .await
                        {
                            tracing::error!(error = %error, server_id = %server_id, "queued moderation actions could not be dispatched");
                            break;
                        }
                    }
                    "server.status" => {
                        let status = match serde_json::from_value::<ServerStatus>(envelope.payload)
                        {
                            Ok(status) if valid_status(&status) => status,
                            _ => break,
                        };
                        match save_agent_status(&state, server_id, connection_id, &status).await {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, server_id = %server_id, "agent status could not be saved");
                                break;
                            }
                        }
                        if send_agent_message(
                            &mut socket,
                            "server.status.ack",
                            Some(envelope.message_id),
                            json!({}),
                        )
                        .await
                        .is_err()
                        {
                            break;
                        }
                        if let Err(error) =
                            dispatch_pending_commands(&state, &mut socket, server_id, connection_id)
                                .await
                        {
                            tracing::error!(error = %error, server_id = %server_id, "queued server commands could not be dispatched");
                            break;
                        }
                        if let Err(error) = dispatch_pending_moderation_actions(
                            &state,
                            &mut socket,
                            server_id,
                            connection_id,
                        )
                        .await
                        {
                            tracing::error!(
                                error = %error,
                                server_id = %server_id,
                                "queued moderation actions could not be dispatched"
                            );
                            break;
                        }
                    }
                    "players.snapshot" => {
                        let snapshot =
                            match serde_json::from_value::<PlayerSnapshot>(envelope.payload) {
                                Ok(snapshot) if valid_player_snapshot(&snapshot) => snapshot,
                                _ => break,
                            };
                        match save_agent_players(&state, server_id, connection_id, &snapshot).await
                        {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, server_id = %server_id, "player snapshot could not be persisted");
                                break;
                            }
                        }
                        if send_agent_message(
                            &mut socket,
                            "players.snapshot.ack",
                            Some(snapshot.snapshot_id),
                            json!({"snapshot_id": snapshot.snapshot_id}),
                        )
                        .await
                        .is_err()
                        {
                            break;
                        }
                    }
                    "server.logs" => {
                        let batch = match serde_json::from_value::<ServerLogBatch>(envelope.payload)
                        {
                            Ok(batch) if valid_server_log_batch(&batch) => batch,
                            _ => break,
                        };
                        match save_agent_logs(&state, server_id, connection_id, &batch).await {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, server_id = %server_id, "server logs could not be persisted");
                                break;
                            }
                        }
                        if send_agent_message(
                            &mut socket,
                            "server.logs.ack",
                            Some(batch.batch_id),
                            json!({"batch_id": batch.batch_id}),
                        )
                        .await
                        .is_err()
                        {
                            break;
                        }
                    }
                    "player.moderation.ack" => {
                        let Some(action_id) = envelope
                            .payload
                            .get("action_id")
                            .and_then(Value::as_str)
                            .and_then(|value| Uuid::parse_str(value).ok())
                        else {
                            break;
                        };
                        match save_agent_moderation_ack(&state, server_id, connection_id, action_id)
                            .await
                        {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, action_id = %action_id, "moderation receipt acknowledgement could not be saved");
                                break;
                            }
                        }
                    }
                    "player.moderation.result" => {
                        let Some(action_id) = envelope
                            .payload
                            .get("action_id")
                            .and_then(Value::as_str)
                            .and_then(|value| Uuid::parse_str(value).ok())
                        else {
                            break;
                        };
                        let Some(success) =
                            envelope.payload.get("success").and_then(Value::as_bool)
                        else {
                            break;
                        };
                        let outcome_unknown = envelope
                            .payload
                            .get("outcome_unknown")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let result_code = envelope
                            .payload
                            .get("result_code")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let message = envelope
                            .payload
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if result_code.is_empty()
                            || result_code.len() > 64
                            || !result_code.bytes().all(|byte| {
                                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
                            })
                            || message.len() > 512
                            || message.chars().any(char::is_control)
                            || (outcome_unknown && success)
                        {
                            break;
                        }
                        match save_agent_moderation_result(
                            &state,
                            server_id,
                            connection_id,
                            action_id,
                            success,
                            outcome_unknown,
                            result_code,
                            message,
                        )
                        .await
                        {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, action_id = %action_id, "moderation execution result could not be saved");
                                break;
                            }
                        }
                    }
                    "command.ack" => {
                        let Some(command_id) = envelope
                            .payload
                            .get("command_id")
                            .and_then(Value::as_str)
                            .and_then(|value| Uuid::parse_str(value).ok())
                        else {
                            break;
                        };
                        match save_agent_command_ack(&state, server_id, connection_id, command_id)
                            .await
                        {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, command_id = %command_id, "server command acknowledgement could not be saved");
                                break;
                            }
                        }
                    }
                    "command.result" => {
                        let Some(command_id) = envelope
                            .payload
                            .get("command_id")
                            .and_then(Value::as_str)
                            .and_then(|value| Uuid::parse_str(value).ok())
                        else {
                            break;
                        };
                        let Some(success) =
                            envelope.payload.get("success").and_then(Value::as_bool)
                        else {
                            break;
                        };
                        let outcome_unknown = envelope
                            .payload
                            .get("outcome_unknown")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let message = envelope
                            .payload
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if message.len() > 512 || message.chars().any(char::is_control) {
                            break;
                        }
                        let output = envelope
                            .payload
                            .get("output")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let output_truncated = envelope
                            .payload
                            .get("output_truncated")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        if !valid_command_output(output) {
                            break;
                        }
                        match save_agent_command_result(
                            &state,
                            server_id,
                            connection_id,
                            command_id,
                            success,
                            outcome_unknown,
                            message,
                            output,
                            output_truncated,
                        )
                        .await
                        {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                tracing::error!(error = %error, command_id = %command_id, "server command result could not be saved");
                                break;
                            }
                        }
                    }
                    _ => break,
                }
            }
            Ok(Message::Ping(payload)) => {
                if socket.send(Message::Pong(payload)).await.is_err() {
                    break;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(Message::Binary(_) | Message::Pong(_)) => {}
        }
    }

    if let Err(error) = sqlx::query(
        "UPDATE servers
         SET connection_state = CASE
                 WHEN last_seen_at IS NOT NULL
                  AND last_seen_at <= NOW() - INTERVAL '45 seconds'
                 THEN 'stale'
                 ELSE 'offline'
             END,
             agent_connection_id = NULL
         WHERE id = $1 AND agent_connection_id = $2",
    )
    .bind(server_id)
    .bind(connection_id)
    .execute(&state.pool)
    .await
    {
        tracing::warn!(error = %error, server_id = %server_id, "agent disconnect state could not be saved");
    }
    if let Err(error) = sqlx::query(
        "UPDATE server_players SET online = FALSE, updated_at = NOW()
         WHERE server_id = $1 AND connection_id = $2 AND online = TRUE",
    )
    .bind(server_id)
    .bind(connection_id)
    .execute(&state.pool)
    .await
    {
        tracing::warn!(error = %error, server_id = %server_id, "disconnected server players could not be marked offline");
    }
    tracing::info!(server_id = %server_id, "Paper agent disconnected");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moderation_requests_enforce_action_reason_and_expiry_rules() {
        let kick = CreateModerationActionRequest {
            action: "kick".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Rule violation".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&kick).is_some());

        let missing_reason = CreateModerationActionRequest {
            reason: None,
            ..kick
        };
        assert!(valid_moderation_request(&missing_reason).is_none());

        let unban = CreateModerationActionRequest {
            action: "unban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: None,
            expires_at: None,
        };
        assert!(valid_moderation_request(&unban).is_some());

        let invalid_expiry = CreateModerationActionRequest {
            action: "ban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Appeal reviewed".to_owned()),
            expires_at: Some(Utc::now() - chrono::Duration::seconds(1)),
        };
        assert!(valid_moderation_request(&invalid_expiry).is_none());

        let invalid_action = CreateModerationActionRequest {
            action: "console".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("not allowed".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&invalid_action).is_none());
    }

    #[test]
    fn player_snapshots_are_bounded_and_validated() {
        let valid = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: Utc::now().timestamp_millis(),
            players: vec![PlayerSnapshotEntry {
                uuid: Uuid::new_v4(),
                username: "Steve_123".to_owned(),
            }],
        };
        assert!(valid_player_snapshot(&valid));

        let duplicate_uuid = Uuid::new_v4();
        let duplicate = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: Utc::now().timestamp_millis(),
            players: vec![
                PlayerSnapshotEntry {
                    uuid: duplicate_uuid,
                    username: "Steve".to_owned(),
                },
                PlayerSnapshotEntry {
                    uuid: duplicate_uuid,
                    username: "Alex".to_owned(),
                },
            ],
        };
        assert!(!valid_player_snapshot(&duplicate));

        let invalid_name = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: Utc::now().timestamp_millis(),
            players: vec![PlayerSnapshotEntry {
                uuid: Uuid::new_v4(),
                username: "Bad Name".to_owned(),
            }],
        };
        assert!(!valid_player_snapshot(&invalid_name));

        let oversized = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: Utc::now().timestamp_millis(),
            players: (0..201)
                .map(|index| PlayerSnapshotEntry {
                    uuid: Uuid::new_v4(),
                    username: format!("Player{index}"),
                })
                .collect(),
        };
        assert!(!valid_player_snapshot(&oversized));
    }

    #[test]
    fn server_commands_are_normalized_and_bounded() {
        assert_eq!(
            valid_server_command(" say hello "),
            Some("say hello".to_owned())
        );
        assert_eq!(valid_server_command("/list"), Some("list".to_owned()));
        assert_eq!(valid_server_command("   "), None);
        assert_eq!(valid_server_command("say hello\nstop"), None);
        assert_eq!(valid_server_command(&"x".repeat(257)), None);
    }

    #[test]
    fn command_output_is_bounded_and_rejects_control_characters() {
        assert!(valid_command_output("first line\nsecond line"));
        assert!(valid_command_output(&"x".repeat(8192)));
        assert!(!valid_command_output(&"x".repeat(8193)));
        assert!(!valid_command_output(
            &(0..101).map(|_| "line").collect::<Vec<_>>().join("\n")
        ));
        assert!(!valid_command_output("unsafe\u{0007}output"));
    }

    #[test]
    fn server_log_batches_are_bounded_and_validated() {
        let entry = || ServerLogInput {
            event_id: Uuid::new_v4(),
            occurred_at_ms: Utc::now().timestamp_millis(),
            level: "INFO".to_owned(),
            logger: "MinecraftServer".to_owned(),
            message: "server started".to_owned(),
        };
        let valid = ServerLogBatch {
            batch_id: Uuid::new_v4(),
            entries: vec![entry()],
        };
        assert!(valid_server_log_batch(&valid));

        let oversized_batch = ServerLogBatch {
            batch_id: Uuid::new_v4(),
            entries: (0..21).map(|_| entry()).collect(),
        };
        assert!(!valid_server_log_batch(&oversized_batch));

        let oversized_message = ServerLogBatch {
            batch_id: Uuid::new_v4(),
            entries: vec![ServerLogInput {
                message: "x".repeat(2049),
                ..entry()
            }],
        };
        assert!(!valid_server_log_batch(&oversized_message));

        let invalid_level = ServerLogBatch {
            batch_id: Uuid::new_v4(),
            entries: vec![ServerLogInput {
                level: "TRACE".to_owned(),
                ..entry()
            }],
        };
        assert!(!valid_server_log_batch(&invalid_level));

        let control_character = ServerLogBatch {
            batch_id: Uuid::new_v4(),
            entries: vec![ServerLogInput {
                message: "unsafe\u{0007}log".to_owned(),
                ..entry()
            }],
        };
        assert!(!valid_server_log_batch(&control_character));
    }

    #[test]
    fn moderation_requests_validate_action_reason_and_expiry() {
        let kick = CreateModerationActionRequest {
            action: "kick".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Rule violation".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&kick).is_some());

        let permanent_ban = CreateModerationActionRequest {
            action: "ban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Repeated abuse".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&permanent_ban).is_some());

        let temporary_ban = CreateModerationActionRequest {
            expires_at: Some(Utc::now() + chrono::Duration::days(7)),
            ..permanent_ban
        };
        assert!(valid_moderation_request(&temporary_ban).is_some());

        let unban = CreateModerationActionRequest {
            action: "unban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: None,
            expires_at: None,
        };
        assert!(valid_moderation_request(&unban).is_some());

        let missing_reason = CreateModerationActionRequest {
            reason: None,
            ..kick
        };
        assert!(valid_moderation_request(&missing_reason).is_none());

        let empty_reason = CreateModerationActionRequest {
            action: "ban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("  ".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&empty_reason).is_none());

        let control_reason = CreateModerationActionRequest {
            action: "kick".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("bad\nreason".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&control_reason).is_none());

        let long_reason = CreateModerationActionRequest {
            action: "kick".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("x".repeat(257)),
            expires_at: None,
        };
        assert!(valid_moderation_request(&long_reason).is_none());

        let invalid_expiry_action = CreateModerationActionRequest {
            action: "kick".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Rule violation".to_owned()),
            expires_at: Some(Utc::now() + chrono::Duration::days(1)),
        };
        assert!(valid_moderation_request(&invalid_expiry_action).is_none());

        let expired_ban = CreateModerationActionRequest {
            action: "ban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Rule violation".to_owned()),
            expires_at: Some(Utc::now() - chrono::Duration::seconds(1)),
        };
        assert!(valid_moderation_request(&expired_ban).is_none());

        let excessive_ban = CreateModerationActionRequest {
            action: "ban".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Rule violation".to_owned()),
            expires_at: Some(Utc::now() + chrono::Duration::days(3651)),
        };
        assert!(valid_moderation_request(&excessive_ban).is_none());

        let unsupported_action = CreateModerationActionRequest {
            action: "mute".to_owned(),
            player_uuid: Uuid::new_v4(),
            reason: Some("Rule violation".to_owned()),
            expires_at: None,
        };
        assert!(valid_moderation_request(&unsupported_action).is_none());
    }

    #[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
    async fn dispatch_connection_lock_serializes_reconnect_until_dispatch_finishes(pool: PgPool) {
        use tokio::sync::oneshot;

        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let server_id = Uuid::new_v4();
        let old_connection_id = Uuid::new_v4();
        let new_connection_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
             VALUES ($1, $2, $2, 'Dispatch Lock Test', 'test-hash')",
        )
        .bind(user_id)
        .bind(format!("{user_id}@dispatch-lock.test"))
        .execute(&pool)
        .await
        .expect("test user should be created");

        sqlx::query(
            "INSERT INTO accounts (id, name, created_by)
             VALUES ($1, 'Dispatch Lock Account', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be created");

        sqlx::query(
            "INSERT INTO servers (id, account_id, name, connection_state, agent_connection_id)
             VALUES ($1, $2, 'Dispatch Lock Server', 'online', $3)",
        )
        .bind(server_id)
        .bind(account_id)
        .bind(old_connection_id)
        .execute(&pool)
        .await
        .expect("test server should be created");

        let mut dispatch_transaction = pool
            .begin()
            .await
            .expect("dispatch transaction should begin");
        assert!(
            lock_active_agent_connection(
                &mut dispatch_transaction,
                server_id,
                old_connection_id,
            )
            .await
            .expect("active connection lock should succeed"),
            "the current connection should acquire the dispatch lock"
        );

        let reconnect_pool = pool.clone();
        let (pid_sender, pid_receiver) = oneshot::channel();
        let reconnect_task = tokio::spawn(async move {
            let mut reconnect_transaction = reconnect_pool
                .begin()
                .await
                .expect("reconnect transaction should begin");
            let backend_pid = sqlx::query_scalar::<_, i32>("SELECT pg_backend_pid()")
                .fetch_one(&mut *reconnect_transaction)
                .await
                .expect("reconnect backend PID should be available");
            pid_sender
                .send(backend_pid)
                .expect("test should receive reconnect backend PID");

            sqlx::query(
                "UPDATE servers
                 SET agent_connection_id = $2, connection_state = 'reconnecting'
                 WHERE id = $1",
            )
            .bind(server_id)
            .bind(new_connection_id)
            .execute(&mut *reconnect_transaction)
            .await
            .expect("reconnect should update the server after dispatch releases its lock");
            reconnect_transaction
                .commit()
                .await
                .expect("reconnect transaction should commit");
        });

        let reconnect_pid = pid_receiver
            .await
            .expect("reconnect backend PID should arrive");
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let wait_event = sqlx::query_scalar::<_, Option<String>>(
                    "SELECT wait_event_type
                     FROM pg_stat_activity
                     WHERE pid = $1",
                )
                .bind(reconnect_pid)
                .fetch_optional(&pool)
                .await
                .expect("reconnect wait state should be readable")
                .flatten();
                if wait_event.as_deref() == Some("Lock") {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("reconnect UPDATE should block on the dispatch-held server row lock");

        dispatch_transaction
            .commit()
            .await
            .expect("dispatch should release the server row lock");

        tokio::time::timeout(Duration::from_secs(5), reconnect_task)
            .await
            .expect("reconnect should proceed after dispatch commits")
            .expect("reconnect task should not panic");

        let active_connection = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT agent_connection_id FROM servers WHERE id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("active connection should be readable");
        assert_eq!(active_connection, Some(new_connection_id));

        let mut stale_dispatch_transaction = pool
            .begin()
            .await
            .expect("stale dispatch transaction should begin");
        assert!(
            !lock_active_agent_connection(
                &mut stale_dispatch_transaction,
                server_id,
                old_connection_id,
            )
            .await
            .expect("stale connection check should succeed"),
            "the previous connection must not acquire the dispatch lock after reconnect"
        );
        stale_dispatch_transaction
            .rollback()
            .await
            .expect("stale dispatch transaction should roll back");
    }

    #[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
    async fn pairing_websocket_handshake_heartbeat_status_and_revocation(pool: PgPool) {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;

        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let server_id = Uuid::new_v4();
        let pairing_token = new_secret();

        sqlx::query(
            "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
             VALUES ($1, 'agent-test@example.com', 'agent-test@example.com', 'Agent Test', 'test-hash')",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test user should be created");

        sqlx::query(
            "INSERT INTO accounts (id, name, created_by) VALUES ($1, 'Agent Test Account', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be created");

        sqlx::query(
            "INSERT INTO servers (id, account_id, name, connection_state)
             VALUES ($1, $2, 'Integration Paper', 'offline')",
        )
        .bind(server_id)
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("test server should be created");

        sqlx::query(
            "INSERT INTO server_pairing_tokens
             (id, account_id, server_id, token_hash, created_by, expires_at)
             VALUES ($1, $2, $3, $4, $5, NOW() + INTERVAL '10 minutes')",
        )
        .bind(Uuid::new_v4())
        .bind(account_id)
        .bind(server_id)
        .bind(hash_secret(&pairing_token))
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("pairing token should be created");

        let state = AgentState::new(pool.clone());
        let pair_response = pair_agent(
            State(state.clone()),
            Json(PairRequest {
                pairing_token: pairing_token.clone(),
            }),
        )
        .await;
        assert_eq!(pair_response.status(), StatusCode::OK);
        let pair_body = axum::body::to_bytes(pair_response.into_body(), 16 * 1024)
            .await
            .expect("pair response body should be readable");
        let pair_json: Value =
            serde_json::from_slice(&pair_body).expect("pair response should be JSON");
        let credential = pair_json["credential"]
            .as_str()
            .expect("pair response should include credential")
            .to_owned();
        assert_eq!(
            pair_json["protocol_version"].as_u64(),
            Some(u64::from(PROTOCOL_VERSION))
        );

        let duplicate_pair =
            pair_agent(State(state.clone()), Json(PairRequest { pairing_token })).await;
        assert_eq!(duplicate_pair.status(), StatusCode::BAD_REQUEST);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test listener should bind");
        let address = listener.local_addr().expect("listener address");
        let app = public_routes().with_state(state.clone());
        let server_task = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("test WebSocket server should run");
        });

        let mut request = format!("ws://{address}/api/v1/agent/connect")
            .into_client_request()
            .expect("WebSocket request should be valid");
        request.headers_mut().insert(
            AUTHORIZATION,
            format!("Bearer {credential}")
                .parse()
                .expect("authorization header should be valid"),
        );
        let (mut socket, _) = tokio_tungstenite::connect_async(request)
            .await
            .expect("valid server credential should connect");

        let hello_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": hello_id,
                    "message_type": "hello",
                    "payload": {
                        "plugin_version": "0.1.0",
                        "paper_version": "Paper-26.3",
                        "minecraft_version": "26.3",
                        "java_version": "25",
                        "capabilities": ["heartbeat", "server.status"]
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("hello should be sent");
        let welcome = socket
            .next()
            .await
            .expect("welcome should arrive")
            .expect("welcome frame should be valid");
        let welcome_text = welcome.into_text().expect("welcome should be text");
        let welcome_json: Value =
            serde_json::from_str(&welcome_text).expect("welcome should be JSON");
        assert_eq!(welcome_json["message_type"], "welcome");
        assert_eq!(
            welcome_json["correlation_id"].as_str(),
            Some(hello_id.to_string().as_str())
        );

        let moderation_claims = AuthClaims {
            sub: user_id.to_string(),
            account_id,
            session_id: Uuid::new_v4(),
            exp: usize::MAX,
            iss: "orvex-test".to_owned(),
            aud: "orvex-test".to_owned(),
            permissions: vec!["players.moderate".to_owned()],
        };
        let moderation_response = create_moderation_action(
            State(state.clone()),
            axum::Extension(moderation_claims),
            Path(server_id),
            Json(CreateModerationActionRequest {
                action: "ban".to_owned(),
                player_uuid: Uuid::new_v4(),
                reason: Some("Integration test moderation".to_owned()),
                expires_at: None,
            }),
        )
        .await;
        assert_eq!(moderation_response.status(), StatusCode::ACCEPTED);
        let moderation_body = axum::body::to_bytes(moderation_response.into_body(), 16 * 1024)
            .await
            .expect("moderation response body should be readable");
        let moderation_json: Value =
            serde_json::from_slice(&moderation_body).expect("moderation response should be JSON");
        let moderation_action_id = moderation_json["id"]
            .as_str()
            .and_then(|value| Uuid::parse_str(value).ok())
            .expect("moderation response should include an action ID");
        assert_eq!(moderation_json["status"], "queued");

        let forbidden_history = list_moderation_actions(
            State(state.clone()),
            axum::Extension(AuthClaims {
                sub: user_id.to_string(),
                account_id,
                session_id: Uuid::new_v4(),
                exp: usize::MAX,
                iss: "orvex-test".to_owned(),
                aud: "orvex-test".to_owned(),
                permissions: vec!["players.moderate".to_owned()],
            }),
            Path(server_id),
            Query(ModerationActionsQuery { limit: Some(10) }),
        )
        .await;
        assert_eq!(forbidden_history.status(), StatusCode::FORBIDDEN);

        let history_response = list_moderation_actions(
            State(state.clone()),
            axum::Extension(AuthClaims {
                sub: user_id.to_string(),
                account_id,
                session_id: Uuid::new_v4(),
                exp: usize::MAX,
                iss: "orvex-test".to_owned(),
                aud: "orvex-test".to_owned(),
                permissions: vec!["moderation.read".to_owned()],
            }),
            Path(server_id),
            Query(ModerationActionsQuery { limit: Some(10) }),
        )
        .await;
        assert_eq!(history_response.status(), StatusCode::OK);
        let history_body = axum::body::to_bytes(history_response.into_body(), 16 * 1024)
            .await
            .expect("moderation history body should be readable");
        let history_json: Value =
            serde_json::from_slice(&history_body).expect("moderation history should be JSON");
        assert_eq!(history_json.as_array().map(Vec::len), Some(1));
        assert_eq!(history_json[0]["id"], moderation_action_id.to_string());

        let cross_account_response = create_moderation_action(
            State(state.clone()),
            axum::Extension(AuthClaims {
                sub: user_id.to_string(),
                account_id: Uuid::new_v4(),
                session_id: Uuid::new_v4(),
                exp: usize::MAX,
                iss: "orvex-test".to_owned(),
                aud: "orvex-test".to_owned(),
                permissions: vec!["players.moderate".to_owned()],
            }),
            Path(server_id),
            Json(CreateModerationActionRequest {
                action: "kick".to_owned(),
                player_uuid: Uuid::new_v4(),
                reason: Some("Cross-account isolation test".to_owned()),
                expires_at: None,
            }),
        )
        .await;
        assert_eq!(cross_account_response.status(), StatusCode::NOT_FOUND);

        let heartbeat_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": heartbeat_id,
                    "message_type": "heartbeat",
                    "payload": {}
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("heartbeat should be sent");
        let heartbeat_ack = socket
            .next()
            .await
            .expect("heartbeat acknowledgement should arrive")
            .expect("heartbeat acknowledgement frame should be valid")
            .into_text()
            .expect("heartbeat acknowledgement should be text");
        let heartbeat_json: Value =
            serde_json::from_str(&heartbeat_ack).expect("heartbeat ack should be JSON");
        assert_eq!(heartbeat_json["message_type"], "heartbeat.ack");
        assert_eq!(
            heartbeat_json["correlation_id"].as_str(),
            Some(heartbeat_id.to_string().as_str())
        );

        let moderation_execute = socket
            .next()
            .await
            .expect("moderation action should be dispatched")
            .expect("moderation dispatch frame should be valid")
            .into_text()
            .expect("moderation dispatch should be text");
        let moderation_execute_json: Value =
            serde_json::from_str(&moderation_execute).expect("moderation dispatch should be JSON");
        assert_eq!(
            moderation_execute_json["message_type"],
            "player.moderation.execute"
        );
        assert_eq!(
            moderation_execute_json["payload"]["action_id"],
            moderation_action_id.to_string()
        );
        assert_eq!(moderation_execute_json["payload"]["action"], "ban");
        assert!(moderation_execute_json["payload"]["delivery_expires_at"].is_string());

        let moderation_ack_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": moderation_ack_id,
                    "message_type": "player.moderation.ack",
                    "payload": {"action_id": moderation_action_id}
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("moderation receipt acknowledgement should be sent");

        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                let status = sqlx::query_scalar::<_, String>(
                    "SELECT status FROM moderation_actions WHERE id = $1",
                )
                .bind(moderation_action_id)
                .fetch_one(&pool)
                .await
                .expect("moderation receipt state should be readable");
                if status == "running" {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("moderation receipt should be persisted before final result");

        let moderation_result_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": moderation_result_id,
                    "message_type": "player.moderation.result",
                    "payload": {
                        "action_id": moderation_action_id,
                        "success": true,
                        "outcome_unknown": false,
                        "result_code": "ban_applied",
                        "message": "Player ban was applied."
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("moderation final result should be sent");

        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                let status = sqlx::query_scalar::<_, String>(
                    "SELECT status FROM moderation_actions WHERE id = $1",
                )
                .bind(moderation_action_id)
                .fetch_one(&pool)
                .await
                .expect("moderation final state should be readable");
                if status == "succeeded" {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("moderation final result should be persisted");

        let stored_moderation = sqlx::query_as::<_, (String, Option<String>, Option<String>)>(
            "SELECT status, result_code, result_message
             FROM moderation_actions WHERE id = $1",
        )
        .bind(moderation_action_id)
        .fetch_one(&pool)
        .await
        .expect("moderation result should be persisted");
        assert_eq!(
            stored_moderation,
            (
                "succeeded".to_owned(),
                Some("ban_applied".to_owned()),
                Some("Player ban was applied.".to_owned())
            )
        );
        let moderation_audit_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM account_audit_events
             WHERE account_id = $1 AND target_id = $2
               AND action IN ('player.moderation.requested', 'player.moderation.completed')",
        )
        .bind(account_id)
        .bind(moderation_action_id.to_string())
        .fetch_one(&pool)
        .await
        .expect("moderation audit events should be persisted");
        assert_eq!(moderation_audit_count, 2);

        let status_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": status_id,
                    "message_type": "server.status",
                    "payload": {
                        "online_players": 2,
                        "max_players": 20,
                        "tps": 19.8,
                        "mspt": 12.0,
                        "memory_used_bytes": 512,
                        "memory_max_bytes": 1024,
                        "uptime_seconds": 120
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("server status should be sent");
        let status_ack = socket
            .next()
            .await
            .expect("status acknowledgement should arrive")
            .expect("status acknowledgement frame should be valid")
            .into_text()
            .expect("status acknowledgement should be text");
        let status_json: Value =
            serde_json::from_str(&status_ack).expect("status ack should be JSON");
        assert_eq!(status_json["message_type"], "server.status.ack");
        assert_eq!(
            status_json["correlation_id"].as_str(),
            Some(status_id.to_string().as_str())
        );

        let stored_status = sqlx::query_scalar::<_, SqlJson<Value>>(
            "SELECT current_status FROM server_agent_state WHERE server_id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("server status should be persisted");
        assert_eq!(stored_status.0["online_players"], 2);
        assert_eq!(stored_status.0["tps"], 19.8);

        let sample_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM server_metric_samples WHERE server_id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("server metric history should be persisted");
        assert_eq!(sample_count, 1);

        let player_snapshot_id = Uuid::new_v4();
        let player_uuid = Uuid::new_v4();
        let observed_at_ms = Utc::now().timestamp_millis();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": player_snapshot_id,
                    "message_type": "players.snapshot",
                    "payload": {
                        "snapshot_id": player_snapshot_id,
                        "observed_at_ms": observed_at_ms,
                        "players": [{"uuid": player_uuid, "username": "TestPlayer"}]
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("player snapshot should be sent");
        let player_ack = socket
            .next()
            .await
            .expect("player snapshot acknowledgement should arrive")
            .expect("player snapshot acknowledgement frame should be valid")
            .into_text()
            .expect("player snapshot acknowledgement should be text");
        let player_ack_json: Value =
            serde_json::from_str(&player_ack).expect("player snapshot ack should be JSON");
        assert_eq!(player_ack_json["message_type"], "players.snapshot.ack");
        assert_eq!(
            player_ack_json["correlation_id"].as_str(),
            Some(player_snapshot_id.to_string().as_str())
        );

        let stored_player = sqlx::query_as::<_, (String, bool)>(
            "SELECT username, online FROM server_players
             WHERE server_id = $1 AND player_uuid = $2",
        )
        .bind(server_id)
        .bind(player_uuid)
        .fetch_one(&pool)
        .await
        .expect("player presence should be persisted");
        assert_eq!(stored_player, ("TestPlayer".to_owned(), true));

        let empty_snapshot_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": empty_snapshot_id,
                    "message_type": "players.snapshot",
                    "payload": {
                        "snapshot_id": empty_snapshot_id,
                        "observed_at_ms": observed_at_ms + 1,
                        "players": []
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("empty player snapshot should be sent");
        let empty_player_ack = socket
            .next()
            .await
            .expect("empty snapshot acknowledgement should arrive")
            .expect("empty snapshot acknowledgement frame should be valid")
            .into_text()
            .expect("empty snapshot acknowledgement should be text");
        let empty_player_ack_json: Value =
            serde_json::from_str(&empty_player_ack).expect("empty snapshot ack should be JSON");
        assert_eq!(
            empty_player_ack_json["message_type"],
            "players.snapshot.ack"
        );
        let player_online = sqlx::query_scalar::<_, bool>(
            "SELECT online FROM server_players
             WHERE server_id = $1 AND player_uuid = $2",
        )
        .bind(server_id)
        .bind(player_uuid)
        .fetch_one(&pool)
        .await
        .expect("player presence state should be readable");
        assert!(!player_online);

        let log_batch_id = Uuid::new_v4();
        let log_event_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": log_batch_id,
                    "message_type": "server.logs",
                    "payload": {
                        "batch_id": log_batch_id,
                        "entries": [{
                            "event_id": log_event_id,
                            "occurred_at_ms": Utc::now().timestamp_millis(),
                            "level": "INFO",
                            "logger": "MinecraftServer",
                            "message": "ORVEX integration log event"
                        }]
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("server log batch should be sent");
        let logs_ack = socket
            .next()
            .await
            .expect("server log acknowledgement should arrive")
            .expect("server log acknowledgement frame should be valid")
            .into_text()
            .expect("server log acknowledgement should be text");
        let logs_json: Value =
            serde_json::from_str(&logs_ack).expect("server log ack should be JSON");
        assert_eq!(logs_json["message_type"], "server.logs.ack");
        assert_eq!(
            logs_json["correlation_id"].as_str(),
            Some(log_batch_id.to_string().as_str())
        );

        let stored_logs = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM server_logs
             WHERE server_id = $1 AND event_id = $2",
        )
        .bind(server_id)
        .bind(log_event_id)
        .fetch_one(&pool)
        .await
        .expect("server log should be persisted");
        assert_eq!(stored_logs, 1);

        let claims = AuthClaims {
            sub: user_id.to_string(),
            account_id,
            session_id: Uuid::new_v4(),
            exp: usize::MAX,
            iss: "orvex-test".into(),
            aud: "orvex-test".into(),
            permissions: vec!["servers.read".into(), "logs.read".into()],
        };
        let logs_response = list_server_logs(
            State(state.clone()),
            axum::Extension(claims.clone()),
            Path(server_id),
            Query(ServerLogsQuery { limit: Some(10) }),
        )
        .await;
        assert_eq!(logs_response.status(), StatusCode::OK);

        let metrics_response = server_metrics(
            State(state.clone()),
            axum::Extension(claims),
            Path(server_id),
            Query(MetricsQuery { range: None }),
        )
        .await;
        assert_eq!(metrics_response.status(), StatusCode::OK);
        let metrics_body = axum::body::to_bytes(metrics_response.into_body(), 16 * 1024)
            .await
            .expect("metrics response body should be readable");
        let metrics_json: Value =
            serde_json::from_slice(&metrics_body).expect("metrics response should be JSON");
        assert_eq!(metrics_json.as_array().map(Vec::len), Some(1));
        assert_eq!(metrics_json[0]["avg_tps"], 19.8);
        assert_eq!(metrics_json[0]["sample_count"], 1);

        let first_connection_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT agent_connection_id FROM servers WHERE id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("first connection ID should be readable")
        .expect("first connection should be active");

        // A second connection takes ownership. The first socket must not
        // overwrite or clear the newer connection state.
        let mut second_request = format!("ws://{address}/api/v1/agent/connect")
            .into_client_request()
            .expect("second WebSocket request should be valid");
        second_request.headers_mut().insert(
            AUTHORIZATION,
            format!("Bearer {credential}")
                .parse()
                .expect("second authorization header should be valid"),
        );
        let (mut second_socket, _) = tokio_tungstenite::connect_async(second_request)
            .await
            .expect("second connection with active credential should connect");
        let second_hello_id = Uuid::new_v4();
        second_socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": second_hello_id,
                    "message_type": "hello",
                    "payload": {
                        "plugin_version": "0.1.1",
                        "paper_version": "Paper-26.3",
                        "minecraft_version": "26.3",
                        "java_version": "25",
                        "capabilities": ["heartbeat", "server.status"]
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("second hello should be sent");
        let second_welcome = second_socket
            .next()
            .await
            .expect("second welcome should arrive")
            .expect("second welcome frame should be valid")
            .into_text()
            .expect("second welcome should be text");
        let second_welcome_json: Value =
            serde_json::from_str(&second_welcome).expect("second welcome should be JSON");
        assert_eq!(second_welcome_json["message_type"], "welcome");

        let second_connection_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT agent_connection_id FROM servers WHERE id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("second connection ID should be readable")
        .expect("second connection should be active");
        assert_ne!(first_connection_id, second_connection_id);

        let ack_command_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO server_commands
             (id, account_id, server_id, created_by, command, status)
             VALUES ($1, $2, $3, $4, 'say ack-fencing-test', 'sent')",
        )
        .bind(ack_command_id)
        .bind(account_id)
        .bind(server_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("ack fencing command should be created");
        assert!(
            !save_agent_command_ack(&state, server_id, first_connection_id, ack_command_id)
                .await
                .expect("stale command acknowledgement should be rejected")
        );
        assert!(
            save_agent_command_ack(&state, server_id, second_connection_id, ack_command_id)
                .await
                .expect("active command acknowledgement should be accepted")
        );
        sqlx::query(
            "UPDATE server_commands
             SET status = 'succeeded', started_at = NULL, completed_at = NOW()
             WHERE id = $1",
        )
        .bind(ack_command_id)
        .execute(&pool)
        .await
        .expect("ack terminal-state fixture should be created");
        assert!(
            !save_agent_command_ack(&state, server_id, second_connection_id, ack_command_id)
                .await
                .expect("terminal command acknowledgement should be rejected")
        );
        let terminal_ack_started_at = sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
            "SELECT started_at FROM server_commands WHERE id = $1",
        )
        .bind(ack_command_id)
        .fetch_one(&pool)
        .await
        .expect("terminal acknowledgement timestamp should be readable");
        assert!(terminal_ack_started_at.is_none());

        let result_command_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO server_commands
             (id, account_id, server_id, created_by, command, status)
             VALUES ($1, $2, $3, $4, 'say result-fencing-test', 'sent')",
        )
        .bind(result_command_id)
        .bind(account_id)
        .bind(server_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("result fencing command should be created");
        assert!(
            !save_agent_command_result(
                &state,
                server_id,
                first_connection_id,
                result_command_id,
                true,
                false,
                "stale session",
                "must not be stored",
                false,
            )
            .await
            .expect("stale command result should be rejected")
        );
        assert!(
            save_agent_command_result(
                &state,
                server_id,
                second_connection_id,
                result_command_id,
                true,
                false,
                "accepted",
                "active session result",
                false,
            )
            .await
            .expect("active command result should be accepted")
        );
        let fenced_result = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT status, result_output FROM server_commands WHERE id = $1",
        )
        .bind(result_command_id)
        .fetch_one(&pool)
        .await
        .expect("fenced command result should be readable");
        assert_eq!(
            fenced_result,
            (
                "succeeded".to_owned(),
                Some("active session result".to_owned())
            )
        );
        assert!(
            !save_agent_command_result(
                &state,
                server_id,
                second_connection_id,
                result_command_id,
                false,
                false,
                "duplicate result must not replace the first result",
                "overwritten output",
                true,
            )
            .await
            .expect("duplicate terminal command result should be rejected")
        );
        let immutable_result = sqlx::query_as::<_, (String, Option<String>, Option<String>, bool)>(
            "SELECT status, result_message, result_output, output_truncated
             FROM server_commands WHERE id = $1",
        )
        .bind(result_command_id)
        .fetch_one(&pool)
        .await
        .expect("terminal command result should remain readable");
        assert_eq!(
            immutable_result,
            (
                "succeeded".to_owned(),
                Some("accepted".to_owned()),
                Some("active session result".to_owned()),
                false,
            )
        );
        let unknown_command_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO server_commands
             (id, account_id, server_id, created_by, command, status,
              result_message, result_output, output_truncated, completed_at)
             VALUES ($1, $2, $3, $4, 'say unknown-result-test', 'unknown',
                     'initial unknown', 'initial output', FALSE, NOW())",
        )
        .bind(unknown_command_id)
        .bind(account_id)
        .bind(server_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("unknown result fixture should be created");
        assert!(
            !save_agent_command_result(
                &state,
                server_id,
                second_connection_id,
                unknown_command_id,
                false,
                true,
                "duplicate unknown result",
                "must not overwrite",
                true,
            )
            .await
            .expect("duplicate unknown result should be rejected")
        );
        let unchanged_unknown =
            sqlx::query_as::<_, (String, Option<String>, Option<String>, bool)>(
                "SELECT status, result_message, result_output, output_truncated
             FROM server_commands WHERE id = $1",
            )
            .bind(unknown_command_id)
            .fetch_one(&pool)
            .await
            .expect("unknown command result should remain readable");
        assert_eq!(
            unchanged_unknown,
            (
                "unknown".to_owned(),
                Some("initial unknown".to_owned()),
                Some("initial output".to_owned()),
                false,
            )
        );
        assert!(
            save_agent_command_result(
                &state,
                server_id,
                second_connection_id,
                unknown_command_id,
                true,
                false,
                "late definitive result",
                "confirmed output",
                false,
            )
            .await
            .expect("late definitive result should resolve unknown state")
        );
        let resolved_unknown = sqlx::query_as::<_, (String, Option<String>, Option<String>, bool)>(
            "SELECT status, result_message, result_output, output_truncated
             FROM server_commands WHERE id = $1",
        )
        .bind(unknown_command_id)
        .fetch_one(&pool)
        .await
        .expect("resolved command result should be readable");
        assert_eq!(
            resolved_unknown,
            (
                "succeeded".to_owned(),
                Some("late definitive result".to_owned()),
                Some("confirmed output".to_owned()),
                false,
            )
        );
        let snapshot_cursor = sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
            "SELECT last_player_snapshot_at FROM servers WHERE id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("new connection should reset the player snapshot cursor");
        assert!(snapshot_cursor.is_none());

        let reconnect_snapshot_time = Utc::now().timestamp_millis();
        let reconnect_snapshot = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: reconnect_snapshot_time,
            players: vec![PlayerSnapshotEntry {
                uuid: player_uuid,
                username: "ReconnectPlayer".to_owned(),
            }],
        };
        let stale_connection_snapshot = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: reconnect_snapshot_time + 1,
            players: vec![PlayerSnapshotEntry {
                uuid: Uuid::new_v4(),
                username: "StaleSocket".to_owned(),
            }],
        };
        assert!(
            !save_agent_players(
                &state,
                server_id,
                first_connection_id,
                &stale_connection_snapshot
            )
            .await
            .expect("replaced connection player snapshot should be fenced")
        );
        assert!(
            save_agent_players(&state, server_id, second_connection_id, &reconnect_snapshot)
                .await
                .expect("new connection player snapshot should be saved")
        );
        let reconnected_player = sqlx::query_as::<_, (bool, String, Uuid)>(
            "SELECT online, username, connection_id FROM server_players
             WHERE server_id = $1 AND player_uuid = $2",
        )
        .bind(server_id)
        .bind(player_uuid)
        .fetch_one(&pool)
        .await
        .expect("reconnected player presence should be readable");
        assert_eq!(
            reconnected_player,
            (true, "ReconnectPlayer".to_owned(), second_connection_id)
        );

        let older_snapshot = PlayerSnapshot {
            snapshot_id: Uuid::new_v4(),
            observed_at_ms: reconnect_snapshot_time - 1,
            players: Vec::new(),
        };
        assert!(
            save_agent_players(&state, server_id, second_connection_id, &older_snapshot)
                .await
                .expect("stale snapshot should be safely acknowledged")
        );
        let player_after_stale_snapshot = sqlx::query_scalar::<_, bool>(
            "SELECT online FROM server_players
             WHERE server_id = $1 AND player_uuid = $2",
        )
        .bind(server_id)
        .bind(player_uuid)
        .fetch_one(&pool)
        .await
        .expect("player presence should remain readable");
        assert!(player_after_stale_snapshot);

        let stale_status = ServerStatus {
            online_players: 0,
            max_players: 20,
            tps: Some(1.0),
            mspt: Some(500.0),
            memory_used_bytes: Some(1),
            memory_max_bytes: Some(1024),
            uptime_seconds: Some(1),
        };
        assert!(
            !save_agent_status(&state, server_id, first_connection_id, &stale_status)
                .await
                .expect("stale connection status should be safely rejected")
        );
        let status_after_stale_write = sqlx::query_scalar::<_, SqlJson<Value>>(
            "SELECT current_status FROM server_agent_state WHERE server_id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("current status should remain readable");
        assert_eq!(status_after_stale_write.0["online_players"], 2);
        assert_eq!(status_after_stale_write.0["tps"], 19.8);

        let stale_heartbeat_id = Uuid::new_v4();
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "message_id": stale_heartbeat_id,
                    "message_type": "heartbeat",
                    "payload": {}
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("old socket heartbeat should be delivered for fencing check");
        let _ = tokio::time::timeout(Duration::from_secs(2), socket.next())
            .await
            .expect("old socket should be closed promptly");

        let active_connection_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT agent_connection_id FROM servers WHERE id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("active connection ID should be readable");
        assert!(active_connection_id.is_some());
        let active_state =
            sqlx::query_scalar::<_, String>("SELECT connection_state FROM servers WHERE id = $1")
                .bind(server_id)
                .fetch_one(&pool)
                .await
                .expect("active connection state should be readable");
        assert_eq!(active_state, "online");

        let pending_pairing_token = new_secret();
        sqlx::query(
            "INSERT INTO server_pairing_tokens
             (id, account_id, server_id, token_hash, created_by, expires_at)
             VALUES ($1, $2, $3, $4, $5, NOW() + INTERVAL '10 minutes')",
        )
        .bind(Uuid::new_v4())
        .bind(account_id)
        .bind(server_id)
        .bind(hash_secret(&pending_pairing_token))
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("replacement pending pairing token should be created");

        let claims = AuthClaims {
            sub: user_id.to_string(),
            account_id,
            session_id: Uuid::nil(),
            exp: usize::MAX,
            iss: "orvex-test".to_owned(),
            aud: "orvex-test".to_owned(),
            permissions: vec!["servers.manage".to_owned()],
        };
        let disconnect_response = disconnect_agent(
            State(state.clone()),
            axum::Extension(claims),
            Path(server_id),
        )
        .await;
        assert_eq!(disconnect_response.status(), StatusCode::NO_CONTENT);
        assert!(
            !mark_agent_seen(&state, server_id, Uuid::nil())
                .await
                .expect("revoked server should reject heartbeat")
        );

        let revoked = sqlx::query_scalar::<_, bool>(
            "SELECT revoked_at IS NOT NULL
             FROM server_agent_credentials WHERE server_id = $1",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("credential revocation should be persisted");
        assert!(revoked);

        let state_after_disconnect =
            sqlx::query_scalar::<_, String>("SELECT connection_state FROM servers WHERE id = $1")
                .bind(server_id)
                .fetch_one(&pool)
                .await
                .expect("server state should be readable");
        assert_eq!(state_after_disconnect, "offline");

        let rejected_pairing = pair_agent(
            State(state.clone()),
            Json(PairRequest {
                pairing_token: pending_pairing_token,
            }),
        )
        .await;
        assert_eq!(rejected_pairing.status(), StatusCode::BAD_REQUEST);

        let mut revoked_request = format!("ws://{address}/api/v1/agent/connect")
            .into_client_request()
            .expect("revoked credential request should be valid");
        revoked_request.headers_mut().insert(
            AUTHORIZATION,
            format!("Bearer {credential}")
                .parse()
                .expect("revoked credential header should be valid"),
        );
        assert!(
            tokio_tungstenite::connect_async(revoked_request)
                .await
                .is_err(),
            "revoked credential must not open a new WebSocket"
        );

        let _ = second_socket.close(None).await;
        server_task.abort();
    }

    #[test]
    fn generated_agent_secrets_are_hex_and_only_hashes_are_persisted() {
        let secret = new_secret();
        assert_eq!(secret.len(), 64);
        assert!(
            secret
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert_eq!(hash_secret(&secret).len(), 32);
        let generated: std::collections::HashSet<_> = (0..128).map(|_| new_secret()).collect();
        assert_eq!(generated.len(), 128);
        assert_ne!(hash_secret(&secret), secret.as_bytes());
    }

    #[test]
    fn server_name_validation_trims_and_rejects_invalid_names() {
        assert_eq!(
            valid_server_name("  Survival  ").as_deref(),
            Some("Survival")
        );
        assert!(valid_server_name(" ").is_none());
        assert!(valid_server_name("x".repeat(65).as_str()).is_none());
        assert!(valid_server_name("server\nname").is_none());
    }

    #[test]
    fn agent_status_validation_rejects_impossible_values() {
        let valid = ServerStatus {
            online_players: 5,
            max_players: 20,
            tps: Some(19.9),
            mspt: Some(12.5),
            memory_used_bytes: Some(100),
            memory_max_bytes: Some(200),
            uptime_seconds: Some(60),
        };
        assert!(valid_status(&valid));
        let invalid = ServerStatus {
            online_players: 21,
            ..valid
        };
        assert!(!valid_status(&invalid));
    }

    #[test]
    fn agent_protocol_is_versioned() {
        assert_eq!(PROTOCOL_VERSION, 1);
        assert_eq!(PAIRING_TOKEN_TTL_MINUTES, 10);
        assert_eq!(MAX_AGENT_MESSAGE_BYTES, 64 * 1024);
    }

    #[test]
    fn agent_envelope_accepts_valid_protocol_v1_messages() {
        let message_id = Uuid::new_v4();
        let raw = json!({
            "protocol_version": 1,
            "message_id": message_id,
            "message_type": "hello",
            "payload": {
                "plugin_version": "0.1.0",
                "paper_version": "Paper-26.3",
                "minecraft_version": "26.3",
                "java_version": "25",
                "capabilities": ["heartbeat", "server.status"]
            }
        });
        let parsed = parse_agent_envelope(&raw.to_string()).expect("valid envelope");
        assert_eq!(parsed.protocol_version, PROTOCOL_VERSION);
        assert_eq!(parsed.message_id, message_id);
        assert_eq!(parsed.message_type, "hello");
    }

    #[test]
    fn agent_envelope_rejects_malformed_wrong_version_and_oversized_messages() {
        assert!(parse_agent_envelope("not-json").is_none());
        assert!(
            parse_agent_envelope(
                &json!({
                    "protocol_version": 2,
                    "message_id": Uuid::new_v4(),
                    "message_type": "hello",
                    "payload": {}
                })
                .to_string()
            )
            .is_none()
        );
        assert!(parse_agent_envelope(&"x".repeat(MAX_AGENT_MESSAGE_BYTES + 1)).is_none());
    }

    #[test]
    fn hello_validation_enforces_required_metadata_and_capability_limits() {
        let valid = AgentHello {
            plugin_version: "0.1.0".to_owned(),
            paper_version: "Paper-26.3".to_owned(),
            minecraft_version: "26.3".to_owned(),
            java_version: "25".to_owned(),
            capabilities: vec!["heartbeat".to_owned(), "server.status".to_owned()],
        };
        assert!(valid_hello(&valid));

        let missing_version = AgentHello {
            plugin_version: " ".to_owned(),
            ..valid.clone()
        };
        assert!(!valid_hello(&missing_version));

        let too_many_capabilities = AgentHello {
            capabilities: (0..=32).map(|index| format!("cap-{index}")).collect(),
            ..valid
        };
        assert!(!valid_hello(&too_many_capabilities));
    }

    #[test]
    fn status_validation_checks_tps_mspt_memory_and_player_bounds() {
        let valid = ServerStatus {
            online_players: 20,
            max_players: 20,
            tps: Some(20.0),
            mspt: Some(50.0),
            memory_used_bytes: Some(200),
            memory_max_bytes: Some(200),
            uptime_seconds: Some(60),
        };
        assert!(valid_status(&valid));

        assert!(!valid_status(&ServerStatus {
            tps: Some(20.1),
            ..valid
        }));
        assert!(!valid_status(&ServerStatus {
            mspt: Some(-0.1),
            ..valid
        }));
        assert!(!valid_status(&ServerStatus {
            memory_used_bytes: Some(201),
            ..valid
        }));
        assert!(!valid_status(&ServerStatus {
            online_players: 21,
            ..valid
        }));
    }

    #[test]
    fn outbound_protocol_messages_include_version_and_correlation() {
        let correlation_id = Uuid::new_v4();
        let message = AgentOutbound {
            protocol_version: PROTOCOL_VERSION,
            message_id: Uuid::new_v4(),
            message_type: "heartbeat.ack",
            correlation_id: Some(correlation_id),
            payload: json!({}),
        };
        let value = serde_json::to_value(message).expect("serializable message");
        assert_eq!(value["protocol_version"], PROTOCOL_VERSION);
        assert_eq!(value["message_type"], "heartbeat.ack");
        assert_eq!(value["correlation_id"], correlation_id.to_string());
        assert!(value["message_id"].as_str().is_some());
    }
    #[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
    async fn server_command_admission_enforces_rate_and_pending_limits(pool: PgPool) {
        let user_id = Uuid::new_v4();
        let second_user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let server_id = Uuid::new_v4();

        for (id, email, name) in [
            (user_id, "command-owner@example.com", "Command Owner"),
            (second_user_id, "command-staff@example.com", "Command Staff"),
        ] {
            sqlx::query(
                "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
                 VALUES ($1, $2, $2, $3, 'test-hash')",
            )
            .bind(id)
            .bind(email)
            .bind(name)
            .execute(&pool)
            .await
            .expect("test user should be created");
        }

        sqlx::query(
            "INSERT INTO accounts (id, name, created_by)
             VALUES ($1, 'Command Admission Account', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be created");

        sqlx::query(
            "INSERT INTO servers (id, account_id, name, connection_state, last_seen_at)
             VALUES ($1, $2, 'Command Admission Paper', 'online', NOW())",
        )
        .bind(server_id)
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("online test server should be created");

        let state = AgentState::new(pool.clone());
        let mut requests = tokio::task::JoinSet::new();
        for index in 0..(SERVER_COMMAND_MAX_PER_MINUTE + 10) {
            let state = state.clone();
            requests.spawn(async move {
                let claims = AuthClaims {
                    sub: user_id.to_string(),
                    account_id,
                    session_id: Uuid::new_v4(),
                    exp: usize::MAX,
                    iss: "orvex-test".to_owned(),
                    aud: "orvex-test".to_owned(),
                    permissions: vec!["commands.execute".to_owned()],
                };
                create_server_command(
                    State(state),
                    axum::Extension(claims),
                    Path(server_id),
                    Json(CreateServerCommandRequest {
                        command: format!("say admitted-{index}"),
                    }),
                )
                .await
                .status()
            });
        }

        let mut accepted = 0;
        let mut rate_limited = 0;
        while let Some(result) = requests.join_next().await {
            match result.expect("command admission request should complete") {
                StatusCode::ACCEPTED => accepted += 1,
                StatusCode::TOO_MANY_REQUESTS => rate_limited += 1,
                status => panic!("unexpected command admission status: {status}"),
            }
        }
        assert_eq!(accepted, SERVER_COMMAND_MAX_PER_MINUTE);
        assert_eq!(rate_limited, 10);

        sqlx::query(
            "INSERT INTO server_commands (id, account_id, server_id, created_by, command)
             SELECT gen_random_uuid(), $1, $2, $3, 'say pending-cap-fill'
             FROM generate_series(1, 20)",
        )
        .bind(account_id)
        .bind(server_id)
        .bind(second_user_id)
        .execute(&pool)
        .await
        .expect("pending queue should be filled to its cap");

        let queue_limited = create_server_command(
            State(state.clone()),
            axum::Extension(AuthClaims {
                sub: second_user_id.to_string(),
                account_id,
                session_id: Uuid::new_v4(),
                exp: usize::MAX,
                iss: "orvex-test".to_owned(),
                aud: "orvex-test".to_owned(),
                permissions: vec!["commands.execute".to_owned()],
            }),
            Path(server_id),
            Json(CreateServerCommandRequest {
                command: "say queue-is-full".to_owned(),
            }),
        )
        .await;
        assert_eq!(queue_limited.status(), StatusCode::TOO_MANY_REQUESTS);

        let pending_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM server_commands
             WHERE server_id = $1 AND status IN ('queued', 'sent', 'running')
               AND expires_at > NOW()",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("pending command count should be readable");
        assert_eq!(pending_count, SERVER_COMMAND_MAX_PENDING);

        let audit_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM account_audit_events
             WHERE account_id = $1 AND action = 'server.command_queued'",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .expect("command audit count should be readable");
        assert_eq!(audit_count, i64::from(SERVER_COMMAND_MAX_PER_MINUTE));
    }
    #[allow(clippy::too_many_lines)]
    #[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
    async fn moderation_action_admission_enforces_concurrent_rate_and_pending_limits(pool: PgPool) {
        let user_id = Uuid::new_v4();
        let second_user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let server_id = Uuid::new_v4();

        for (id, email, name) in [
            (user_id, "moderation-owner@example.com", "Moderation Owner"),
            (
                second_user_id,
                "moderation-staff@example.com",
                "Moderation Staff",
            ),
        ] {
            sqlx::query(
                "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
                 VALUES ($1, $2, $2, $3, 'test-hash')",
            )
            .bind(id)
            .bind(email)
            .bind(name)
            .execute(&pool)
            .await
            .expect("test user should be created");
        }

        sqlx::query(
            "INSERT INTO accounts (id, name, created_by)
             VALUES ($1, 'Moderation Admission Account', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be created");

        sqlx::query(
            "INSERT INTO servers (id, account_id, name, connection_state, last_seen_at)
             VALUES ($1, $2, 'Moderation Admission Paper', 'online', NOW())",
        )
        .bind(server_id)
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("online test server should be created");

        let state = AgentState::new(pool.clone());
        let mut requests = tokio::task::JoinSet::new();
        for index in 0..(MODERATION_ACTION_MAX_PER_MINUTE + 10) {
            let state = state.clone();
            requests.spawn(async move {
                let claims = AuthClaims {
                    sub: user_id.to_string(),
                    account_id,
                    session_id: Uuid::new_v4(),
                    exp: usize::MAX,
                    iss: "orvex-test".to_owned(),
                    aud: "orvex-test".to_owned(),
                    permissions: vec!["players.moderate".to_owned()],
                };
                create_moderation_action(
                    State(state),
                    axum::Extension(claims),
                    Path(server_id),
                    Json(CreateModerationActionRequest {
                        action: "kick".to_owned(),
                        player_uuid: Uuid::new_v4(),
                        reason: Some(format!("Concurrent moderation request {index}")),
                        expires_at: None,
                    }),
                )
                .await
                .status()
            });
        }

        let mut accepted = 0;
        let mut rate_limited = 0;
        while let Some(result) = requests.join_next().await {
            match result.expect("moderation admission request should complete") {
                StatusCode::ACCEPTED => accepted += 1,
                StatusCode::TOO_MANY_REQUESTS => rate_limited += 1,
                status => panic!("unexpected moderation admission status: {status}"),
            }
        }
        assert_eq!(accepted, MODERATION_ACTION_MAX_PER_MINUTE);
        assert_eq!(rate_limited, 10);

        sqlx::query(
            "INSERT INTO moderation_actions
             (id, account_id, server_id, actor_user_id, player_uuid, action, reason)
             SELECT gen_random_uuid(), $1, $2, $3, gen_random_uuid(), 'kick', 'pending cap fill'
             FROM generate_series(1, 80)",
        )
        .bind(account_id)
        .bind(server_id)
        .bind(second_user_id)
        .execute(&pool)
        .await
        .expect("pending moderation queue should be filled to its cap");

        let queue_limited = create_moderation_action(
            State(state),
            axum::Extension(AuthClaims {
                sub: second_user_id.to_string(),
                account_id,
                session_id: Uuid::new_v4(),
                exp: usize::MAX,
                iss: "orvex-test".to_owned(),
                aud: "orvex-test".to_owned(),
                permissions: vec!["players.moderate".to_owned()],
            }),
            Path(server_id),
            Json(CreateModerationActionRequest {
                action: "kick".to_owned(),
                player_uuid: Uuid::new_v4(),
                reason: Some("queue is full".to_owned()),
                expires_at: None,
            }),
        )
        .await;
        assert_eq!(queue_limited.status(), StatusCode::TOO_MANY_REQUESTS);

        let pending_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM moderation_actions
             WHERE server_id = $1 AND status IN ('queued', 'sent', 'running')
               AND delivery_expires_at > NOW()",
        )
        .bind(server_id)
        .fetch_one(&pool)
        .await
        .expect("pending moderation action count should be readable");
        assert_eq!(pending_count, MODERATION_ACTION_MAX_PENDING);
    }
}

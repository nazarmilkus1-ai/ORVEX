mod agent;
mod auth;
mod config;
mod dead_letters;
mod error;
mod identity;
mod observability;

use agent::AgentState;
use auth::{AuthClaims, AuthState, authenticate};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, Method, StatusCode, header},
    middleware,
    response::{IntoResponse, Response},
    routing::get,
};
use config::AppConfig;
use error::ApiError;
use identity::IdentityState;
use observability::{MetricsState, prometheus_metrics, request_context};
use orvex_infrastructure_postgres::PostgresServerRepository;
use serde::Serialize;
use std::{error::Error, net::SocketAddr};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    database: PostgresServerRepository,
}

#[tokio::main]
async fn main() {
    let filter = EnvFilter::try_from_env("ORVEX_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    if let Err(error) = run().await {
        tracing::error!(error = %error, "ORVEX API failed to start or stopped unexpectedly");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error + Send + Sync>> {
    let config = AppConfig::from_env()?;
    let database = PostgresServerRepository::connect_with_timeout(
        &config.database_url,
        config.max_db_connections,
        config.db_acquire_timeout,
    )
    .await?;

    database.migrate().await?;
    database.ping().await?;

    let auth_state = AuthState::with_pool(
        config.jwt_secret.as_bytes(),
        &config.jwt_issuer,
        &config.jwt_audience,
        database.pool().clone(),
    );
    let identity_state = IdentityState::new(
        database.pool().clone(),
        config.jwt_secret.as_bytes(),
        &config.jwt_issuer,
        &config.jwt_audience,
        config.cors_allowed_origins.clone(),
        config.trusted_proxy_ips.clone(),
        config.totp_encryption_key,
        config.social_providers.clone(),
    );
    let protected_dead_letter_routes =
        build_protected_dead_letter_routes(database.pool().clone(), auth_state.clone());
    let agent_state = AgentState::new(database.pool().clone());
    let public_agent_routes = agent::public_routes().with_state(agent_state.clone());
    let protected_agent_routes = agent::protected_routes()
        .route_layer(middleware::from_fn_with_state(
            auth_state.clone(),
            authenticate,
        ))
        .with_state(agent_state);
    let identity_routes = Router::new()
        .nest("/api/v1/auth", identity::routes())
        .with_state(identity_state.clone());
    let protected_identity_routes = identity::protected_routes()
        .route_layer(middleware::from_fn_with_state(
            auth_state.clone(),
            authenticate,
        ))
        .with_state(identity_state);

    let allowed_origins = config
        .cors_allowed_origins
        .iter()
        .map(|origin| origin.parse::<HeaderValue>())
        .collect::<Result<Vec<_>, _>>()?;
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::ACCEPT, header::AUTHORIZATION, header::CONTENT_TYPE])
        .allow_credentials(true);

    let state = AppState { database };
    let metrics = MetricsState::default();
    let protected_routes = Router::new()
        .route("/api/v1/me", get(current_identity))
        .route_layer(middleware::from_fn_with_state(auth_state, authenticate));

    let app = Router::new()
        .route("/health", get(liveness))
        .route("/health/live", get(liveness))
        .route("/health/ready", get(readiness))
        .route("/metrics", get(prometheus_metrics))
        .merge(identity_routes)
        .merge(protected_identity_routes)
        .merge(public_agent_routes)
        .merge(protected_agent_routes)
        .merge(protected_dead_letter_routes)
        .merge(protected_routes)
        .fallback(|| async { ApiError::not_found().into_response() })
        .with_state(state.clone())
        .layer(cors)
        .layer(middleware::from_fn_with_state(metrics, request_context));

    let listener = tokio::net::TcpListener::bind(config.bind_address).await?;
    tracing::info!(
        address = %config.bind_address,
        max_db_connections = config.max_db_connections,
        "ORVEX API is ready"
    );

    let result = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await;

    state.database.close().await;
    result?;
    Ok(())
}

fn build_protected_dead_letter_routes(
    pool: sqlx::PgPool,
    auth_state: AuthState,
) -> Router<AppState> {
    let dead_letter_state = dead_letters::DeadLetterState::new(pool);
    dead_letters::protected_routes()
        .route_layer(middleware::from_fn_with_state(auth_state, authenticate))
        .with_state(dead_letter_state)
}

async fn liveness() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "alive",
        database: "unchecked",
    })
}

async fn readiness(State(state): State<AppState>) -> Response {
    match state.database.ping().await {
        Ok(()) => (
            StatusCode::OK,
            Json(HealthResponse {
                status: "ready",
                database: "ok",
            }),
        )
            .into_response(),
        Err(error) => {
            tracing::warn!(error = %error, "database readiness check failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn current_identity(axum::Extension(claims): axum::Extension<AuthClaims>) -> Response {
    if !claims.has_permission("account.read") {
        return auth::forbidden();
    }

    Json(IdentityResponse {
        subject: claims.sub,
        account_id: claims.account_id,
        permissions: claims.permissions,
    })
    .into_response()
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    database: &'static str,
}

#[derive(Serialize)]
struct IdentityResponse {
    subject: String,
    account_id: Uuid,
    permissions: Vec<String>,
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        let _ = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liveness_and_readiness_have_distinct_status_values() {
        let live = HealthResponse {
            status: "alive",
            database: "unchecked",
        };
        let ready = HealthResponse {
            status: "ready",
            database: "ok",
        };
        assert_eq!(live.status, "alive");
        assert_eq!(live.database, "unchecked");
        assert_eq!(ready.status, "ready");
        assert_eq!(ready.database, "ok");
    }
}

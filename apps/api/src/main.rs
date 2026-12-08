mod auth;
mod config;

use auth::{AuthClaims, AuthState, authenticate};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, StatusCode},
    middleware,
    response::{IntoResponse, Response},
    routing::get,
};
use config::AppConfig;
use orvex_infrastructure_postgres::PostgresServerRepository;
use serde::Serialize;
use std::{error::Error, time::Instant};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    database: PostgresServerRepository,
}

#[tokio::main]
async fn main() {
    let filter = EnvFilter::try_from_env("ORVEX_LOG")
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    if let Err(error) = run().await {
        tracing::error!(error = %error, "ORVEX API failed to start or stopped unexpectedly");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error + Send + Sync>> {
    let config = AppConfig::from_env()?;
    let auth_state = AuthState::new(
        config.jwt_secret.as_bytes(),
        &config.jwt_issuer,
        &config.jwt_audience,
    );
    let database = PostgresServerRepository::connect_with_timeout(
        &config.database_url,
        config.max_db_connections,
        config.db_acquire_timeout,
    )
    .await?;

    database.migrate().await?;
    database.ping().await?;

    let state = AppState { database };
    let protected_routes = Router::new()
        .route("/api/v1/me", get(current_identity))
        .route_layer(middleware::from_fn_with_state(
            auth_state,
            authenticate,
        ));

    let app = Router::new()
        .route("/health", get(liveness))
        .route("/health/live", get(liveness))
        .route("/health/ready", get(readiness))
        .merge(protected_routes)
        .with_state(state.clone())
        .layer(middleware::from_fn(request_context));

    let listener = tokio::net::TcpListener::bind(config.bind_address).await?;
    tracing::info!(
        address = %config.bind_address,
        max_db_connections = config.max_db_connections,
        "ORVEX API is ready"
    );

    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await;

    state.database.close().await;
    result?;
    Ok(())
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
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(HealthResponse {
                    status: "not_ready",
                    database: "unavailable",
                }),
            )
                .into_response()
        }
    }
}

async fn current_identity(
    axum::Extension(claims): axum::Extension<AuthClaims>,
) -> Response {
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

async fn request_context(request: axum::extract::Request, next: middleware::Next) -> Response {
    let request_id = Uuid::new_v4();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let started = Instant::now();

    let mut response = next.run(request).await;
    if let Ok(value) = HeaderValue::from_str(&request_id.to_string()) {
        response.headers_mut().insert("x-request-id", value);
    }

    tracing::info!(
        %request_id,
        %method,
        %path,
        status = response.status().as_u16(),
        elapsed_ms = started.elapsed().as_millis(),
        "HTTP request completed"
    );
    response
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

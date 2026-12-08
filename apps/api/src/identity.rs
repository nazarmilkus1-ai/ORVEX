use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{auth::AuthClaims, error::ApiError};

const ACCESS_TOKEN_SECONDS: i64 = 15 * 60;
const REFRESH_TOKEN_DAYS: i64 = 30;
const EMAIL_VERIFICATION_HOURS: i64 = 24;

#[derive(Clone)]
pub struct IdentityState {
    pool: PgPool,
    encoding_key: EncodingKey,
    issuer: String,
    audience: String,
}

impl IdentityState {
    #[must_use]
    pub fn new(pool: PgPool, secret: &[u8], issuer: &str, audience: &str) -> Self {
        Self {
            pool,
            encoding_key: EncodingKey::from_secret(secret),
            issuer: issuer.to_owned(),
            audience: audience.to_owned(),
        }
    }
}

pub fn routes() -> Router<IdentityState> {
    Router::new()
        .route("/register", post(register))
        .route("/verify-email", post(verify_email))
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterRequest {
    email: String,
    password: String,
    display_name: String,
    account_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifyEmailRequest {
    token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginRequest {
    email: String,
    password: String,
    account_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefreshRequest {
    refresh_token: String,
}

#[derive(Serialize)]
struct RegisterResponse {
    status: &'static str,
    message: &'static str,
}

#[derive(Serialize)]
struct TokenResponse {
    token_type: &'static str,
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    user_id: Uuid,
    account_id: Uuid,
    account_name: String,
    permissions: Vec<String>,
}

#[derive(FromRow)]
struct LoginRow {
    user_id: Uuid,
    email: String,
    display_name: String,
    password_hash: String,
    account_id: Uuid,
    account_name: String,
}

async fn register(
    State(state): State<IdentityState>,
    Json(input): Json<RegisterRequest>,
) -> Response {
    let email = input.email.trim().to_lowercase();
    let display_name = input.display_name.trim();
    let account_name = input.account_name.trim();

    if !valid_email(&email)
        || display_name.is_empty()
        || display_name.chars().count() > 80
        || account_name.is_empty()
        || account_name.chars().count() > 80
        || input.password.chars().count() < 12
        || input.password.len() > 1024
    {
        return ApiError::invalid_input().into_response();
    }

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = match Argon2::default().hash_password(input.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(error) => {
            tracing::error!(error = %error, "password hashing failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let user_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    let membership_id = Uuid::new_v4();
    let owner_role_id = Uuid::new_v4();
    let verification_id = Uuid::new_v4();
    let verification_token = Uuid::new_v4().simple().to_string();
    let token_hash = hash_token(&verification_token);
    let expires_at = Utc::now() + Duration::hours(EMAIL_VERIFICATION_HOURS);

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "identity registration transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let insert_user = sqlx::query(
        "INSERT INTO users (id, email, email_normalized, display_name, password_hash) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(input.email.trim())
    .bind(&email)
    .bind(display_name)
    .bind(password_hash)
    .execute(&mut *transaction)
    .await;

    if let Err(error) = insert_user {
        if is_unique_violation(&error) {
            return ApiError::conflict("email_already_registered", "An account with this email already exists")
                .into_response();
        }
        tracing::error!(error = %error, "user registration insert failed");
        return ApiError::service_unavailable().into_response();
    }

    let result = async {
        sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, $2, $3)")
            .bind(account_id)
            .bind(account_name)
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;

        sqlx::query(
            "INSERT INTO account_memberships (id, account_id, user_id) VALUES ($1, $2, $3)",
        )
        .bind(membership_id)
        .bind(account_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;

        sqlx::query("INSERT INTO roles (id, account_id, name, is_owner) VALUES ($1, $2, 'Owner', TRUE)")
            .bind(owner_role_id)
            .bind(account_id)
            .execute(&mut *transaction)
            .await?;

        sqlx::query(
            "INSERT INTO membership_roles (account_id, membership_id, role_id) VALUES ($1, $2, $3)",
        )
        .bind(account_id)
        .bind(membership_id)
        .bind(owner_role_id)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_key) \
             SELECT $1, permission_key FROM permissions",
        )
        .bind(owner_role_id)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "INSERT INTO email_verification_tokens (id, user_id, token_hash, expires_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(verification_id)
        .bind(user_id)
        .bind(token_hash)
        .bind(expires_at)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload) \
             VALUES ($1, $2, 'identity.email_verification_requested', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "user_id": user_id,
            "email": email,
            "verification_token": verification_token,
        })))
        .execute(&mut *transaction)
        .await?;

        Ok::<(), sqlx::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "account registration transaction failed");
        return ApiError::service_unavailable().into_response();
    }

    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "account registration commit failed");
        return ApiError::service_unavailable().into_response();
    }

    (
        StatusCode::ACCEPTED,
        Json(RegisterResponse {
            status: "verification_pending",
            message: "Check your email for a verification link before signing in",
        }),
    )
        .into_response()
}

async fn verify_email(
    State(state): State<IdentityState>,
    Json(input): Json<VerifyEmailRequest>,
) -> Response {
    if input.token.len() != 32 || !input.token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return ApiError::invalid_input().into_response();
    }

    let token_hash = hash_token(&input.token);
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "email verification transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let token = sqlx::query_as::<_, (Uuid, Uuid)>(
        "SELECT id, user_id FROM email_verification_tokens \
         WHERE token_hash = $1 AND consumed_at IS NULL AND expires_at > NOW() FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(&mut *transaction)
    .await;

    let Ok(Some((token_id, user_id))) = token else {
        return ApiError::invalid_or_expired_token().into_response();
    };

    let result = async {
        sqlx::query("UPDATE users SET email_verified_at = NOW(), updated_at = NOW() WHERE id = $1")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE email_verification_tokens SET consumed_at = NOW() WHERE id = $1")
            .bind(token_id)
            .execute(&mut *transaction)
            .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "email verification update failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "email verification commit failed");
        return ApiError::service_unavailable().into_response();
    }

    StatusCode::NO_CONTENT.into_response()
}

async fn login(
    State(state): State<IdentityState>,
    Json(input): Json<LoginRequest>,
) -> Response {
    let email = input.email.trim().to_lowercase();
    if !valid_email(&email) || input.password.is_empty() {
        return ApiError::unauthorized().into_response();
    }

    let query = if let Some(account_id) = input.account_id {
        sqlx::query_as::<_, LoginRow>(
            "SELECT u.id AS user_id, u.email, u.display_name, u.password_hash, \
             a.id AS account_id, a.name AS account_name \
             FROM users u \
             JOIN account_memberships m ON m.user_id = u.id AND m.status = 'active' \
             JOIN accounts a ON a.id = m.account_id \
             WHERE u.email_normalized = $1 AND u.email_verified_at IS NOT NULL \
               AND a.id = $2 LIMIT 1",
        )
        .bind(&email)
        .bind(account_id)
        .fetch_optional(&state.pool)
        .await
    } else {
        sqlx::query_as::<_, LoginRow>(
            "SELECT u.id AS user_id, u.email, u.display_name, u.password_hash, \
             a.id AS account_id, a.name AS account_name \
             FROM users u \
             JOIN account_memberships m ON m.user_id = u.id AND m.status = 'active' \
             JOIN accounts a ON a.id = m.account_id \
             WHERE u.email_normalized = $1 AND u.email_verified_at IS NOT NULL \
             ORDER BY m.created_at ASC LIMIT 1",
        )
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
    };

    let row = match query {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::unauthorized().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "identity login lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let parsed_hash = match PasswordHash::new(&row.password_hash) {
        Ok(hash) => hash,
        Err(error) => {
            tracing::error!(error = %error, "stored password hash is invalid");
            return ApiError::service_unavailable().into_response();
        }
    };
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return ApiError::unauthorized().into_response();
    }

    issue_session(&state, row).await
}

async fn refresh(
    State(state): State<IdentityState>,
    Json(input): Json<RefreshRequest>,
) -> Response {
    if input.refresh_token.len() != 32
        || !input.refresh_token.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return ApiError::unauthorized().into_response();
    }

    let token_hash = hash_token(&input.refresh_token);
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "refresh transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let session = sqlx::query_as::<_, (Uuid, Uuid, Uuid)>(
        "SELECT id, user_id, account_id FROM refresh_sessions \
         WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > NOW() FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(&mut *transaction)
    .await;

    let Ok(Some((session_id, user_id, account_id))) = session else {
        return ApiError::unauthorized().into_response();
    };

    let row = sqlx::query_as::<_, LoginRow>(
        "SELECT u.id AS user_id, u.email, u.display_name, u.password_hash, \
         a.id AS account_id, a.name AS account_name \
         FROM users u \
         JOIN account_memberships m ON m.user_id = u.id AND m.account_id = $2 AND m.status = 'active' \
         JOIN accounts a ON a.id = m.account_id \
         WHERE u.id = $1 AND u.email_verified_at IS NOT NULL",
    )
    .bind(user_id)
    .bind(account_id)
    .fetch_optional(&mut *transaction)
    .await;

    let row = match row {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::unauthorized().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "refresh identity lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let permissions = match load_permissions(&mut *transaction, user_id, account_id).await {
        Ok(permissions) => permissions,
        Err(error) => {
            tracing::error!(error = %error, "refresh permission lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let (access_token, expires_in) = match create_access_token(&state, user_id, account_id, permissions.clone()) {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(error = %error, "access token creation failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let refresh_token = Uuid::new_v4().simple().to_string();
    let new_session_id = Uuid::new_v4();
    let new_hash = hash_token(&refresh_token);
    let new_expires_at = Utc::now() + Duration::days(REFRESH_TOKEN_DAYS);

    let result = async {
        sqlx::query("UPDATE refresh_sessions SET revoked_at = NOW(), replaced_by = $2 WHERE id = $1")
            .bind(session_id)
            .bind(new_session_id)
            .execute(&mut **(&mut transaction))
            .await?;
        sqlx::query(
            "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(new_session_id)
        .bind(user_id)
        .bind(account_id)
        .bind(new_hash)
        .bind(new_expires_at)
        .execute(&mut **(&mut transaction))
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "refresh token rotation failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "refresh token rotation commit failed");
        return ApiError::service_unavailable().into_response();
    }

    Json(TokenResponse {
        token_type: "Bearer",
        access_token,
        refresh_token,
        expires_in,
        user_id: row.user_id,
        account_id: row.account_id,
        account_name: row.account_name,
        permissions,
    })
    .into_response()
}

async fn logout(
    State(state): State<IdentityState>,
    Json(input): Json<RefreshRequest>,
) -> Response {
    if input.refresh_token.len() != 32
        || !input.refresh_token.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return StatusCode::NO_CONTENT.into_response();
    }

    if let Err(error) = sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = NOW() \
         WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(hash_token(&input.refresh_token))
    .execute(&state.pool)
    .await
    {
        tracing::error!(error = %error, "refresh session revocation failed");
        return ApiError::service_unavailable().into_response();
    }

    StatusCode::NO_CONTENT.into_response()
}

async fn issue_session(state: &IdentityState, row: LoginRow) -> Response {
    let permissions = match load_permissions(&state.pool, row.user_id, row.account_id).await {
        Ok(permissions) => permissions,
        Err(error) => {
            tracing::error!(error = %error, "login permission lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let (access_token, expires_in) =
        match create_access_token(state, row.user_id, row.account_id, permissions.clone()) {
            Ok(token) => token,
            Err(error) => {
                tracing::error!(error = %error, "access token creation failed");
                return ApiError::service_unavailable().into_response();
            }
        };

    let refresh_token = Uuid::new_v4().simple().to_string();
    let insert = sqlx::query(
        "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(row.user_id)
    .bind(row.account_id)
    .bind(hash_token(&refresh_token))
    .bind(Utc::now() + Duration::days(REFRESH_TOKEN_DAYS))
    .execute(&state.pool)
    .await;

    if let Err(error) = insert {
        tracing::error!(error = %error, "refresh session insert failed");
        return ApiError::service_unavailable().into_response();
    }

    Json(TokenResponse {
        token_type: "Bearer",
        access_token,
        refresh_token,
        expires_in,
        user_id: row.user_id,
        account_id: row.account_id,
        account_name: row.account_name,
        permissions,
    })
    .into_response()
}

async fn load_permissions(
    executor: impl sqlx::Executor<'_, Database = sqlx::Postgres>,
    user_id: Uuid,
    account_id: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT rp.permission_key \
         FROM account_memberships m \
         JOIN membership_roles mr ON mr.membership_id = m.id \
         JOIN role_permissions rp ON rp.role_id = mr.role_id \
         WHERE m.user_id = $1 AND m.account_id = $2 AND m.status = 'active' \
         ORDER BY rp.permission_key",
    )
    .bind(user_id)
    .bind(account_id)
    .fetch_all(executor)
    .await
}

fn create_access_token(
    state: &IdentityState,
    user_id: Uuid,
    account_id: Uuid,
    permissions: Vec<String>,
) -> Result<(String, i64), jsonwebtoken::errors::Error> {
    let now = Utc::now().timestamp();
    let expires_at = now + ACCESS_TOKEN_SECONDS;
    let claims = AuthClaims {
        sub: user_id.to_string(),
        account_id,
        exp: usize::try_from(expires_at).unwrap_or(0),
        iss: state.issuer.clone(),
        aud: state.audience.clone(),
        permissions,
    };
    let token = encode(&Header::default(), &claims, &state.encoding_key)?;
    Ok((token, ACCESS_TOKEN_SECONDS))
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn valid_email(email: &str) -> bool {
    email.len() <= 254
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
        })
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .is_some_and(|code| code == "23505")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_validation_rejects_obvious_invalid_values() {
        assert!(valid_email("owner@example.com"));
        assert!(!valid_email("owner"));
        assert!(!valid_email("@example.com"));
        assert!(!valid_email("owner@example"));
    }

    #[test]
    fn token_hash_is_fixed_length_and_deterministic() {
        assert_eq!(hash_token("test").len(), 32);
        assert_eq!(hash_token("test"), hash_token("test"));
        assert_ne!(hash_token("test"), hash_token("other"));
    }
}

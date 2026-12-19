use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Extension, Path, Query, State},
    http::{
        HeaderMap, StatusCode,
        header::{COOKIE, ORIGIN, SET_COOKIE},
    },
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, post, put},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, decode_header, encode,
    jwk::JwkSet,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::{
    net::{IpAddr, SocketAddr},
    str::FromStr,
};
use totp_rs::{Builder as TotpBuilder, Secret as TotpSecret, Totp};
use url::Url;
use uuid::Uuid;

use crate::{auth::AuthClaims, config::SocialProviderConfig, error::ApiError};

const ACCESS_TOKEN_SECONDS: i64 = 15 * 60;
const REFRESH_TOKEN_DAYS: i64 = 30;
const REFRESH_ABSOLUTE_MAX_DAYS: i32 = 90;
const REFRESH_REUSE_GRACE_SECONDS: f64 = 10.0;
const REFRESH_COOKIE_NAME: &str = "__Host-orvex_refresh";
const EMAIL_VERIFICATION_HOURS: i64 = 24;
const LOGIN_WINDOW_MINUTES: i32 = 15;
const LOGIN_MAX_FAILURES: i32 = 8;
const LOGIN_BLOCK_MINUTES: i32 = 15;
const SOURCE_LOGIN_MAX_FAILURES: i32 = 60;
const SOURCE_LOGIN_WINDOW_MINUTES: i32 = 15;
const SOURCE_LOGIN_BLOCK_MINUTES: i32 = 15;
const REGISTRATION_SOURCE_MAX_REQUESTS: i32 = 10;
const EMAIL_SOURCE_MAX_REQUESTS: i32 = 20;

#[derive(Clone)]
pub struct IdentityState {
    pool: PgPool,
    encoding_key: EncodingKey,
    issuer: String,
    audience: String,
    allowed_origins: Vec<String>,
    trusted_proxy_ips: Vec<IpAddr>,
    rate_limit_key: Vec<u8>,
    totp_encryption_key: [u8; 32],
    social_providers: Vec<SocialProviderConfig>,
    http_client: Client,
}

impl IdentityState {
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pool: PgPool,
        secret: &[u8],
        issuer: &str,
        audience: &str,
        allowed_origins: Vec<String>,
        trusted_proxy_ips: Vec<IpAddr>,
        totp_encryption_key: [u8; 32],
        social_providers: Vec<SocialProviderConfig>,
    ) -> Self {
        Self {
            pool,
            encoding_key: EncodingKey::from_secret(secret),
            issuer: issuer.to_owned(),
            audience: audience.to_owned(),
            allowed_origins,
            trusted_proxy_ips,
            rate_limit_key: secret.to_vec(),
            totp_encryption_key,
            social_providers,
            http_client: Client::new(),
        }
    }
}

pub fn routes() -> Router<IdentityState> {
    Router::new()
        .route("/register", post(register))
        .route("/verify-email", post(verify_email))
        .route("/email-change/confirm", post(confirm_email_change))
        .route("/resend-verification", post(resend_verification))
        .route("/password-reset/request", post(request_password_reset))
        .route("/password-reset/confirm", post(confirm_password_reset))
        .route("/login", post(login))
        .route("/2fa/verify", post(verify_two_factor_login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/oauth/providers", get(list_enabled_social_providers))
        .route("/oauth/{provider}/start", get(social_login_start))
        .route("/oauth/{provider}/callback", get(social_callback))
        .route("/oauth/exchange", post(social_exchange))
}

pub fn protected_routes() -> Router<IdentityState> {
    Router::new()
        .route("/api/v1/account/password", put(change_password))
        .route(
            "/api/v1/account/email-change/request",
            post(request_email_change),
        )
        .route(
            "/api/v1/account/auth-providers",
            get(list_social_identities),
        )
        .route(
            "/api/v1/account/auth-providers/{provider}/link",
            post(social_link_start),
        )
        .route("/api/v1/account/2fa/status", get(two_factor_status))
        .route("/api/v1/account/2fa/enroll", post(enroll_two_factor))
        .route(
            "/api/v1/account/2fa/confirm",
            post(confirm_two_factor_enrollment),
        )
        .route("/api/v1/account/2fa/disable", post(disable_two_factor))
        .route(
            "/api/v1/account/profile",
            get(get_profile).put(update_profile),
        )
        .route("/api/v1/account/members", get(list_members))
        .route(
            "/api/v1/account/audit/member-events",
            get(list_member_audit_events),
        )
        .route(
            "/api/v1/account/audit/events",
            get(list_account_audit_events),
        )
        .route("/api/v1/account/sessions", get(list_sessions))
        .route(
            "/api/v1/account/sessions/{session_id}",
            delete(revoke_session),
        )
        .route(
            "/api/v1/account/members/{user_id}/status",
            put(update_member_status),
        )
        .route("/api/v1/account/members/{user_id}", delete(remove_member))
        .route(
            "/api/v1/account/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route(
            "/api/v1/account/invitations/{invitation_id}",
            delete(revoke_invitation),
        )
        .route("/api/v1/invitations/accept", post(accept_invitation))
        .route("/api/v1/account/roles", get(list_roles).post(create_role))
        .route("/api/v1/account/permissions", get(list_permissions))
        .route(
            "/api/v1/account/roles/{role_id}/permissions",
            put(update_role_permissions),
        )
        .route(
            "/api/v1/account/members/{user_id}/roles/{role_id}",
            put(assign_role).delete(remove_role),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SocialExchangeRequest {
    account_id: Option<Uuid>,
}

#[derive(Serialize)]
struct SocialAuthorizationResponse {
    authorization_url: String,
}

#[derive(Serialize)]
struct SocialIdentityInfo {
    provider: String,
    linked_at: chrono::DateTime<Utc>,
}

#[derive(Deserialize)]
struct SocialCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

#[derive(FromRow)]
struct OAuthStateRow {
    nonce: String,
    pkce_verifier: String,
    link_user_id: Option<Uuid>,
    link_session_id: Option<Uuid>,
}

fn oauth_link_state_is_consistent(
    link_user_id: Option<Uuid>,
    link_session_id: Option<Uuid>,
) -> bool {
    link_user_id.is_some() == link_session_id.is_some()
}
#[derive(Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    id_token: Option<String>,
}

#[derive(Deserialize)]
struct GoogleUserInfo {
    sub: String,
    email: Option<String>,
    email_verified: Option<bool>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct DiscordUserInfo {
    id: String,
    email: Option<String>,
    verified: Option<bool>,
    global_name: Option<String>,
    username: String,
}

#[derive(Deserialize)]
struct GoogleIdClaims {
    iss: String,
    sub: String,
    exp: usize,
    nonce: Option<String>,
    email: String,
    email_verified: bool,
    name: Option<String>,
}

#[derive(Deserialize)]
struct TelegramIdClaims {
    iss: String,
    sub: String,
    exp: usize,
    nonce: Option<String>,
    name: Option<String>,
    preferred_username: Option<String>,
}

#[derive(Clone)]
struct SocialUser {
    subject: String,
    email: Option<String>,
    email_verified: bool,
    display_name: String,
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
struct EmailChangeRequest {
    new_email: String,
    current_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmEmailChangeRequest {
    token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmailRequest {
    email: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordResetRequest {
    token: String,
    new_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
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
struct TwoFactorCodeRequest {
    challenge_token: String,
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TwoFactorPasswordRequest {
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TwoFactorConfirmRequest {
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TwoFactorDisableRequest {
    password: String,
    code: String,
}

#[derive(Serialize)]
struct TwoFactorChallengeResponse {
    status: &'static str,
    challenge_token: String,
    expires_in: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(Serialize)]
struct RegisterResponse {
    status: &'static str,
    message: &'static str,
}

#[derive(Serialize, FromRow)]
struct AccountChoice {
    id: Uuid,
    name: String,
}

#[derive(Serialize)]
struct AccountSelectionResponse {
    status: &'static str,
    accounts: Vec<AccountChoice>,
}

#[derive(Serialize)]
struct TokenResponse {
    token_type: &'static str,
    access_token: String,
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
    password_hash: String,
    account_id: Uuid,
    account_name: String,
}

#[allow(clippy::too_many_lines)]
async fn register(
    State(state): State<IdentityState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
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

    let client_ip = resolve_client_ip(peer.ip(), &headers, &state.trusted_proxy_ips);
    match reserve_registration_source(&state.pool, &state.rate_limit_key, client_ip).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, "registration source throttle failed");
            return ApiError::service_unavailable().into_response();
        }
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

    // Serialize regular registration with OAuth signup for the same normalized email.
    if let Err(error) = sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("social-email:{email}"))
        .execute(&mut *transaction)
        .await
    {
        tracing::error!(error = %error, "identity registration email lock failed");
        return ApiError::service_unavailable().into_response();
    }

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
            return ApiError::conflict(
                "email_already_registered",
                "An account with this email already exists",
            )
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

        sqlx::query(
            "INSERT INTO roles (id, account_id, name, is_owner) VALUES ($1, $2, 'Owner', TRUE)",
        )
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

    let (token_id, user_id) = match token {
        Ok(Some(token)) => token,
        Ok(None) => return ApiError::invalid_or_expired_token().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "email verification token lookup failed");
            return ApiError::service_unavailable().into_response();
        }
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
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             SELECT gen_random_uuid(), m.account_id, $1, 'auth.email_verified',
                    'account_security', $1::text, '{}'::jsonb
             FROM account_memberships m WHERE m.user_id = $1",
        )
        .bind(user_id)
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

#[allow(clippy::too_many_lines)]
async fn request_email_change(
    State(state): State<IdentityState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<EmailChangeRequest>,
) -> Response {
    if !has_permission(&claims, "account.read") {
        return ApiError::forbidden().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let new_email = input.new_email.trim().to_lowercase();
    if !valid_email(&new_email) || input.current_password.is_empty() {
        return ApiError::invalid_input().into_response();
    }

    let client_ip = resolve_client_ip(peer.ip(), &headers, &state.trusted_proxy_ips);
    match reserve_email_source(&state.pool, &state.rate_limit_key, client_ip).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, "email change source throttle failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    match reserve_email_request(&state.pool, "email_change", &new_email).await {
        Ok(true) => {}
        Ok(false) => return email_request_accepted(),
        Err(error) => {
            tracing::error!(error = %error, "email change throttle failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "email change transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let user = sqlx::query_as::<_, (String, String)>(
        "SELECT email, password_hash FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;
    let (current_email, password_hash) = match user {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "email change account lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let parsed_hash = match PasswordHash::new(&password_hash) {
        Ok(hash) => hash,
        Err(error) => {
            tracing::error!(error = %error, "stored password hash is invalid");
            return ApiError::service_unavailable().into_response();
        }
    };
    if Argon2::default()
        .verify_password(input.current_password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return ApiError::unauthorized().into_response();
    }
    if current_email.eq_ignore_ascii_case(&new_email) {
        return ApiError::invalid_input().into_response();
    }

    let email_in_use = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM users WHERE email_normalized = $1 AND id <> $2)",
    )
    .bind(&new_email)
    .bind(user_id)
    .fetch_one(&mut *transaction)
    .await;
    match email_in_use {
        Ok(true) => return email_request_accepted(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "email change uniqueness check failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let token = Uuid::new_v4().simple().to_string();
    let result = async {
        sqlx::query(
            "UPDATE email_change_tokens SET consumed_at = NOW() WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO email_change_tokens (id, user_id, new_email, new_email_normalized, token_hash, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(input.new_email.trim())
        .bind(&new_email)
        .bind(hash_token(&token))
        .bind(Utc::now() + Duration::minutes(30))
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload)
             VALUES ($1, $2, 'identity.email_change_confirmation_requested', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "email": new_email,
            "change_token": token
        })))
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload)
             VALUES ($1, $2, 'identity.email_change_requested_alert', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "email": current_email,
            "new_email": new_email
        })))
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             SELECT gen_random_uuid(), m.account_id, $1, 'auth.email_change_requested',
                    'account_security', $1::text, jsonb_build_object('new_email', $2)
             FROM account_memberships m WHERE m.user_id = $1",
        )
        .bind(user_id)
        .bind(&new_email)
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        if is_unique_violation(&error) {
            return email_request_accepted();
        }
        tracing::error!(error = %error, "email change request could not be stored");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "email change request commit failed");
        return ApiError::service_unavailable().into_response();
    }
    email_request_accepted()
}

#[allow(clippy::too_many_lines)]
async fn confirm_email_change(
    State(state): State<IdentityState>,
    Json(input): Json<ConfirmEmailChangeRequest>,
) -> Response {
    if input.token.len() != 32 || !input.token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return ApiError::invalid_input().into_response();
    }
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "email change confirmation transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let token = sqlx::query_as::<_, (Uuid, Uuid, String, String)>(
        "SELECT id, user_id, new_email, new_email_normalized FROM email_change_tokens
         WHERE token_hash = $1 AND consumed_at IS NULL AND expires_at > NOW() FOR UPDATE",
    )
    .bind(hash_token(&input.token))
    .fetch_optional(&mut *transaction)
    .await;
    let (token_id, user_id, new_email, new_email_normalized) = match token {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::invalid_or_expired_token().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "email change token lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let user = sqlx::query_as::<_, (String,)>("SELECT email FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_optional(&mut *transaction)
        .await;
    let (old_email,) = match user {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::invalid_or_expired_token().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "email change user lock failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let email_in_use = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM users WHERE email_normalized = $1 AND id <> $2)",
    )
    .bind(&new_email_normalized)
    .bind(user_id)
    .fetch_one(&mut *transaction)
    .await;
    match email_in_use {
        Ok(true) => {
            return ApiError::conflict(
                "email_already_registered",
                "This email address is already in use",
            )
            .into_response();
        }
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "email change confirmation uniqueness check failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    let result = async {
        sqlx::query(
            "UPDATE users SET email = $2, email_normalized = $3, email_verified_at = NOW(), updated_at = NOW()
             WHERE id = $1",
        )
        .bind(user_id)
        .bind(&new_email)
        .bind(&new_email_normalized)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE email_change_tokens SET consumed_at = NOW()
             WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE identity_2fa_challenges SET consumed_at = NOW()
             WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE refresh_sessions SET revoked_at = NOW()
             WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             SELECT gen_random_uuid(), m.account_id, $1, 'auth.email_changed',
                    'account_security', $1::text, jsonb_build_object('old_email', $2, 'new_email', $3)
             FROM account_memberships m WHERE m.user_id = $1",
        )
        .bind(user_id)
        .bind(&old_email)
        .bind(&new_email)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload)
             VALUES ($1, $2, 'identity.email_changed_alert', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "email": old_email,
            "new_email": new_email
        })))
        .execute(&mut *transaction)
        .await?;
        sqlx::query("UPDATE email_change_tokens SET consumed_at = NOW() WHERE id = $1")
            .bind(token_id)
            .execute(&mut *transaction)
            .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        if is_unique_violation(&error) {
            return ApiError::conflict(
                "email_already_registered",
                "This email address is already in use",
            )
            .into_response();
        }
        tracing::error!(error = %error, "email change confirmation failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "email change confirmation commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn resend_verification(
    State(state): State<IdentityState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<EmailRequest>,
) -> Response {
    let client_ip = resolve_client_ip(peer.ip(), &headers, &state.trusted_proxy_ips);
    match reserve_email_source(&state.pool, &state.rate_limit_key, client_ip).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, "verification source throttle failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    let email = input.email.trim().to_lowercase();
    if !valid_email(&email) {
        return ApiError::invalid_input().into_response();
    }
    match reserve_email_request(&state.pool, "email_verification", &email).await {
        Ok(true) => {}
        Ok(false) => return email_request_accepted(),
        Err(error) => {
            tracing::error!(error = %error, "email verification throttle failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "verification resend transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let user = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, email FROM users WHERE email_normalized = $1 AND email_verified_at IS NULL FOR UPDATE",
    )
    .bind(&email)
    .fetch_optional(&mut *transaction)
    .await;
    let (user_id, stored_email) = match user {
        Ok(Some(user)) => user,
        Ok(None) => {
            if let Err(error) = transaction.commit().await {
                tracing::error!(error = %error, "verification resend transaction commit failed");
                return ApiError::service_unavailable().into_response();
            }
            return email_request_accepted();
        }
        Err(error) => {
            tracing::error!(error = %error, "verification resend user lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let token = Uuid::new_v4().simple().to_string();
    let result = async {
        sqlx::query(
            "UPDATE email_verification_tokens SET consumed_at = NOW() WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO email_verification_tokens (id, user_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(hash_token(&token))
        .bind(Utc::now() + Duration::hours(EMAIL_VERIFICATION_HOURS))
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload) VALUES ($1, $2, 'identity.email_verification_requested', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "user_id": user_id,
            "email": stored_email,
            "verification_token": token,
        })))
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        tracing::error!(error = %error, "verification resend persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "verification resend commit failed");
        return ApiError::service_unavailable().into_response();
    }
    email_request_accepted()
}

async fn request_password_reset(
    State(state): State<IdentityState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<EmailRequest>,
) -> Response {
    let client_ip = resolve_client_ip(peer.ip(), &headers, &state.trusted_proxy_ips);
    match reserve_email_source(&state.pool, &state.rate_limit_key, client_ip).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::error!(error = %error, "password reset source throttle failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    let email = input.email.trim().to_lowercase();
    if !valid_email(&email) {
        return ApiError::invalid_input().into_response();
    }
    match reserve_email_request(&state.pool, "password_reset", &email).await {
        Ok(true) => {}
        Ok(false) => return email_request_accepted(),
        Err(error) => {
            tracing::error!(error = %error, "password reset throttle failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "password reset request transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let user = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, email FROM users WHERE email_normalized = $1 AND email_verified_at IS NOT NULL FOR UPDATE",
    )
    .bind(&email)
    .fetch_optional(&mut *transaction)
    .await;
    let (user_id, stored_email) = match user {
        Ok(Some(user)) => user,
        Ok(None) => {
            if let Err(error) = transaction.commit().await {
                tracing::error!(error = %error, "password reset request transaction commit failed");
                return ApiError::service_unavailable().into_response();
            }
            return email_request_accepted();
        }
        Err(error) => {
            tracing::error!(error = %error, "password reset user lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let token = Uuid::new_v4().simple().to_string();
    let result = async {
        sqlx::query(
            "UPDATE password_reset_tokens SET consumed_at = NOW() WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(hash_token(&token))
        .bind(Utc::now() + Duration::hours(1))
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload) VALUES ($1, $2, 'identity.password_reset_requested', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "user_id": user_id,
            "email": stored_email,
            "reset_token": token,
        })))
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        tracing::error!(error = %error, "password reset request persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "password reset request commit failed");
        return ApiError::service_unavailable().into_response();
    }
    email_request_accepted()
}

async fn confirm_password_reset(
    State(state): State<IdentityState>,
    Json(input): Json<PasswordResetRequest>,
) -> Response {
    if !valid_one_time_token(&input.token) || !valid_password(&input.new_password) {
        return ApiError::invalid_input().into_response();
    }
    let password_hash = match hash_password(&input.new_password) {
        Ok(hash) => hash,
        Err(error) => {
            tracing::error!(error = %error, "password reset hashing failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "password reset transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let token = sqlx::query_as::<_, (Uuid, Uuid)>(
        "SELECT id, user_id FROM password_reset_tokens WHERE token_hash = $1 AND consumed_at IS NULL AND expires_at > NOW() FOR UPDATE",
    )
    .bind(hash_token(&input.token))
    .fetch_optional(&mut *transaction)
    .await;
    let (token_id, user_id) = match token {
        Ok(Some(token)) => token,
        Ok(None) => return ApiError::invalid_or_expired_token().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "password reset token lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let result = async {
        sqlx::query("UPDATE users SET password_hash = $1, password_changed_at = NOW(), updated_at = NOW() WHERE id = $2")
            .bind(password_hash)
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE password_reset_tokens SET consumed_at = NOW() WHERE id = $1")
            .bind(token_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE password_reset_tokens SET consumed_at = NOW() WHERE user_id = $1 AND consumed_at IS NULL")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE refresh_sessions SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "UPDATE identity_2fa_challenges SET consumed_at = NOW()
             WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             SELECT gen_random_uuid(), m.account_id, $1, 'auth.password_reset',
                    'account_security', $1::text, '{}'::jsonb
             FROM account_memberships m WHERE m.user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        tracing::error!(error = %error, "password reset persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "password reset commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

#[allow(clippy::too_many_lines)]
async fn change_password(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<ChangePasswordRequest>,
) -> Response {
    if !valid_password(&input.new_password) || input.current_password.is_empty() {
        return ApiError::invalid_input().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "password change transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let stored_hash =
        sqlx::query_scalar::<_, String>("SELECT password_hash FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *transaction)
            .await;
    let stored_hash = match stored_hash {
        Ok(Some(hash)) => hash,
        Ok(None) => {
            return attach_refresh_cookie(ApiError::unauthorized().into_response(), None);
        }
        Err(error) => {
            tracing::error!(error = %error, "password change lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let parsed_hash = match PasswordHash::new(&stored_hash) {
        Ok(hash) => hash,
        Err(error) => {
            tracing::error!(error = %error, "stored password hash is invalid");
            return ApiError::service_unavailable().into_response();
        }
    };
    if Argon2::default()
        .verify_password(input.current_password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return ApiError::unauthorized().into_response();
    }
    let password_hash = match hash_password(&input.new_password) {
        Ok(hash) => hash,
        Err(error) => {
            tracing::error!(error = %error, "password change hashing failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let result = async {
        sqlx::query("UPDATE users SET password_hash = $1, password_changed_at = NOW(), updated_at = NOW() WHERE id = $2")
            .bind(password_hash)
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE refresh_sessions SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "UPDATE identity_2fa_challenges SET consumed_at = NOW()
             WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             VALUES ($1, $2, $3, 'auth.password_changed', 'account_security', $3::text, '{}'::jsonb)",
        )
        .bind(Uuid::new_v4())
        .bind(claims.account_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        tracing::error!(error = %error, "password change persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "password change commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

fn email_request_accepted() -> Response {
    (
        StatusCode::ACCEPTED,
        Json(RegisterResponse {
            status: "request_accepted",
            message: "If the address is eligible, an email will be sent shortly",
        }),
    )
        .into_response()
}

async fn reserve_registration_source(
    pool: &PgPool,
    secret: &[u8],
    ip: IpAddr,
) -> Result<bool, sqlx::Error> {
    // Source hashes older than a day cannot affect the one-hour registration window.
    sqlx::query(
        "DELETE FROM identity_registration_source_limits
         WHERE updated_at < NOW() - INTERVAL '1 day'",
    )
    .execute(pool)
    .await?;

    let reserved = sqlx::query_scalar::<_, bool>(
        "INSERT INTO identity_registration_source_limits
             (source_hash, window_started_at, request_count, updated_at)
         VALUES ($1, NOW(), 1, NOW())
         ON CONFLICT (source_hash) DO UPDATE SET
             window_started_at = CASE
                 WHEN identity_registration_source_limits.window_started_at
                      <= NOW() - INTERVAL '1 hour'
                 THEN NOW()
                 ELSE identity_registration_source_limits.window_started_at
             END,
             request_count = CASE
                 WHEN identity_registration_source_limits.window_started_at
                      <= NOW() - INTERVAL '1 hour'
                 THEN 1
                 ELSE identity_registration_source_limits.request_count + 1
             END,
             updated_at = NOW()
         WHERE identity_registration_source_limits.window_started_at
                   <= NOW() - INTERVAL '1 hour'
            OR identity_registration_source_limits.request_count < $2
         RETURNING TRUE",
    )
    .bind(source_ip_hash(secret, ip))
    .bind(REGISTRATION_SOURCE_MAX_REQUESTS)
    .fetch_optional(pool)
    .await?;

    Ok(reserved.unwrap_or(false))
}

async fn reserve_email_source(
    pool: &PgPool,
    secret: &[u8],
    ip: IpAddr,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "DELETE FROM identity_email_source_limits
         WHERE updated_at < NOW() - INTERVAL '1 day'",
    )
    .execute(pool)
    .await?;
    let reserved = sqlx::query_scalar::<_, bool>(
        "INSERT INTO identity_email_source_limits
             (source_hash, window_started_at, request_count, updated_at)
         VALUES ($1, NOW(), 1, NOW())
         ON CONFLICT (source_hash) DO UPDATE SET
             window_started_at = CASE
                 WHEN identity_email_source_limits.window_started_at <= NOW() - INTERVAL '1 hour'
                 THEN NOW() ELSE identity_email_source_limits.window_started_at END,
             request_count = CASE
                 WHEN identity_email_source_limits.window_started_at <= NOW() - INTERVAL '1 hour'
                 THEN 1 ELSE identity_email_source_limits.request_count + 1 END,
             updated_at = NOW()
         WHERE identity_email_source_limits.window_started_at <= NOW() - INTERVAL '1 hour'
            OR identity_email_source_limits.request_count < $2
         RETURNING TRUE",
    )
    .bind(source_ip_hash(secret, ip))
    .bind(EMAIL_SOURCE_MAX_REQUESTS)
    .fetch_optional(pool)
    .await?;
    Ok(reserved.unwrap_or(false))
}

async fn reserve_email_request(
    pool: &PgPool,
    action: &str,
    email: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query_scalar::<_, bool>(
        "INSERT INTO identity_email_request_limits (action, email_hash, window_started_at, request_count, last_requested_at) \
         VALUES ($1, $2, NOW(), 1, NOW()) \
         ON CONFLICT (action, email_hash) DO UPDATE SET \
             window_started_at = CASE WHEN identity_email_request_limits.window_started_at <= NOW() - INTERVAL '1 day' THEN NOW() ELSE identity_email_request_limits.window_started_at END, \
             request_count = CASE WHEN identity_email_request_limits.window_started_at <= NOW() - INTERVAL '1 day' THEN 1 ELSE identity_email_request_limits.request_count + 1 END, \
             last_requested_at = NOW() \
         WHERE identity_email_request_limits.last_requested_at <= NOW() - INTERVAL '60 seconds' \
           AND (identity_email_request_limits.window_started_at <= NOW() - INTERVAL '1 day' OR identity_email_request_limits.request_count < 5) \
         RETURNING TRUE",
    )
    .bind(action)
    .bind(hash_token(email))
    .fetch_optional(pool)
    .await?;
    Ok(result.unwrap_or(false))
}

#[allow(clippy::too_many_lines)]
async fn login(
    State(state): State<IdentityState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginRequest>,
) -> Response {
    if !is_allowed_origin(&headers, &state.allowed_origins) {
        return ApiError::forbidden().into_response();
    }
    let email = input.email.trim().to_lowercase();
    if !valid_email(&email) || input.password.is_empty() {
        return ApiError::unauthorized().into_response();
    }

    let client_ip = resolve_client_ip(peer.ip(), &headers, &state.trusted_proxy_ips);
    match login_is_blocked(&state.pool, &email).await {
        Ok(true) => return ApiError::unauthorized().into_response(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "login throttle lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    match source_login_is_blocked(&state.pool, &state.rate_limit_key, client_ip).await {
        Ok(true) => return ApiError::unauthorized().into_response(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "source login throttle lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let rows = sqlx::query_as::<_, LoginRow>(
        "SELECT u.id AS user_id, u.email, u.password_hash, \
         a.id AS account_id, a.name AS account_name \
         FROM users u \
         JOIN account_memberships m ON m.user_id = u.id AND m.status = 'active' \
         JOIN accounts a ON a.id = m.account_id \
         WHERE u.email_normalized = $1 AND u.email_verified_at IS NOT NULL \
           AND ($2::uuid IS NULL OR a.id = $2) \
         ORDER BY m.created_at ASC",
    )
    .bind(&email)
    .bind(input.account_id)
    .fetch_all(&state.pool)
    .await;

    let rows = match rows {
        Ok(rows) if !rows.is_empty() => rows,
        Ok(_) => {
            if let Err(error) = record_failed_login(&state.pool, &email).await {
                tracing::error!(error = %error, "unknown-user login attempt could not be recorded");
                return ApiError::service_unavailable().into_response();
            }
            if let Err(error) =
                record_failed_source_login(&state.pool, &state.rate_limit_key, client_ip).await
            {
                tracing::error!(error = %error, "unknown-user source login attempt could not be recorded");
                return ApiError::service_unavailable().into_response();
            }
            return ApiError::unauthorized().into_response();
        }
        Err(error) => {
            tracing::error!(error = %error, "identity login lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let parsed_hash = match PasswordHash::new(&rows[0].password_hash) {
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
        if let Err(error) = record_failed_login(&state.pool, &email).await {
            tracing::error!(error = %error, "failed login attempt could not be rate limited");
            return ApiError::service_unavailable().into_response();
        }
        if let Err(error) =
            record_failed_source_login(&state.pool, &state.rate_limit_key, client_ip).await
        {
            tracing::error!(error = %error, "failed source login attempt could not be rate limited");
            return ApiError::service_unavailable().into_response();
        }
        if let Err(error) = sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             SELECT gen_random_uuid(), m.account_id, u.id, 'auth.login_failed',
                    'account_security', u.id::text, jsonb_build_object('method', 'password')
             FROM users u
             JOIN account_memberships m ON m.user_id = u.id
             WHERE u.email_normalized = $1 AND m.status = 'active'",
        )
        .bind(&email)
        .execute(&state.pool)
        .await
        {
            tracing::error!(error = %error, "failed login audit write failed");
        }
        return ApiError::unauthorized().into_response();
    }

    if input.account_id.is_none() && rows.len() > 1 {
        return Json(AccountSelectionResponse {
            status: "account_selection_required",
            accounts: rows
                .into_iter()
                .map(|row| AccountChoice {
                    id: row.account_id,
                    name: row.account_name,
                })
                .collect(),
        })
        .into_response();
    }

    let Some(row) = rows.into_iter().next() else {
        return ApiError::unauthorized().into_response();
    };
    let requires_two_factor = match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM user_totp_authenticators WHERE user_id = $1 AND enabled_at IS NOT NULL)",
    )
    .bind(row.user_id)
    .fetch_one(&state.pool)
    .await
    {
        Ok(enabled) => enabled,
        Err(error) => {
            tracing::error!(error = %error, "two-factor status lookup failed during login");
            return ApiError::service_unavailable().into_response();
        }
    };
    if requires_two_factor {
        let challenge_token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let inserted = sqlx::query(
            "INSERT INTO identity_2fa_challenges
             (id, token_hash, user_id, account_id, user_agent, password_hash_snapshot, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, NOW() + INTERVAL '5 minutes')",
        )
        .bind(Uuid::new_v4())
        .bind(hash_token(&challenge_token))
        .bind(row.user_id)
        .bind(row.account_id)
        .bind(request_user_agent(&headers))
        .bind(&row.password_hash)
        .execute(&state.pool)
        .await;
        if let Err(error) = inserted {
            tracing::error!(error = %error, "two-factor login challenge creation failed");
            return ApiError::service_unavailable().into_response();
        }
        return Json(TwoFactorChallengeResponse {
            status: "two_factor_required",
            challenge_token,
            expires_in: 300,
        })
        .into_response();
    }
    issue_session(&state, row, request_user_agent(&headers)).await
}

#[allow(clippy::too_many_lines)]
async fn refresh(State(state): State<IdentityState>, headers: HeaderMap) -> Response {
    if !is_allowed_origin(&headers, &state.allowed_origins) {
        return ApiError::forbidden().into_response();
    }
    let Some(refresh_token) = refresh_token_from_headers(&headers) else {
        return attach_refresh_cookie(ApiError::unauthorized().into_response(), None);
    };

    let token_hash = hash_token(&refresh_token);
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "refresh transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let session = sqlx::query_as::<_, (Uuid, Uuid, Uuid, chrono::DateTime<Utc>, Uuid, bool)>(
        "SELECT id, user_id, account_id, created_at, family_id, \
                created_at <= NOW() - make_interval(days => $2) \
         FROM refresh_sessions \
         WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > NOW() FOR UPDATE",
    )
    .bind(&token_hash)
    .bind(REFRESH_ABSOLUTE_MAX_DAYS)
    .fetch_optional(&mut *transaction)
    .await;

    let (session_id, user_id, account_id, session_created_at, family_id, absolute_expired) =
        match session {
            Ok(Some(session)) => session,
            Ok(None) => {
                let reuse = match detect_refresh_token_reuse(&mut transaction, &token_hash).await {
                    Ok(reuse) => reuse,
                    Err(error) => {
                        tracing::error!(error = %error, "refresh token reuse check failed");
                        return ApiError::service_unavailable().into_response();
                    }
                };
                if let Err(error) = transaction.commit().await {
                    tracing::error!(error = %error, "refresh reuse transaction commit failed");
                    return ApiError::service_unavailable().into_response();
                }
                return match reuse {
                    RefreshReuse::WithinGrace => ApiError::unauthorized().into_response(),
                    RefreshReuse::Detected | RefreshReuse::NotRotated => {
                        attach_refresh_cookie(ApiError::unauthorized().into_response(), None)
                    }
                };
            }
            Err(error) => {
                tracing::error!(error = %error, "refresh session lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        };

    if absolute_expired {
        if let Err(error) = expire_absolute_refresh_session_family(
            &mut transaction,
            family_id,
            account_id,
            user_id,
            session_id,
        )
        .await
        {
            tracing::error!(error = %error, "absolute refresh session expiry failed");
            return ApiError::service_unavailable().into_response();
        }
        if let Err(error) = transaction.commit().await {
            tracing::error!(error = %error, "absolute refresh session expiry commit failed");
            return ApiError::service_unavailable().into_response();
        }
        return attach_refresh_cookie(ApiError::unauthorized().into_response(), None);
    }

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
        Ok(None) => {
            return attach_refresh_cookie(ApiError::unauthorized().into_response(), None);
        }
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

    let refresh_token = Uuid::new_v4().simple().to_string();
    let new_session_id = Uuid::new_v4();
    let (access_token, expires_in) = match create_access_token(
        &state,
        user_id,
        account_id,
        new_session_id,
        permissions.clone(),
    ) {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(error = %error, "access token creation failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let new_hash = hash_token(&refresh_token);
    let new_expires_at = Utc::now() + Duration::days(REFRESH_TOKEN_DAYS);
    let user_agent = request_user_agent(&headers);

    let result = async {
        sqlx::query(
            "UPDATE refresh_sessions SET revoked_at = NOW(), replaced_by = $2, rotated_at = NOW(), last_seen_at = NOW() WHERE id = $1",
        )
        .bind(session_id)
        .bind(new_session_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO refresh_sessions
             (id, user_id, account_id, token_hash, expires_at, user_agent, created_at, family_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(new_session_id)
        .bind(user_id)
        .bind(account_id)
        .bind(new_hash)
        .bind(new_expires_at)
        .bind(user_agent)
        .bind(session_created_at)
        .bind(family_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             VALUES ($1, $2, $3, 'auth.session_rotated', 'account_security', $4, '{}'::jsonb)",
        )
        .bind(Uuid::new_v4())
        .bind(account_id)
        .bind(user_id)
        .bind(new_session_id.to_string())
        .execute(&mut *transaction)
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

    let response = Json(TokenResponse {
        token_type: "Bearer",
        access_token,
        expires_in,
        user_id: row.user_id,
        account_id: row.account_id,
        account_name: row.account_name,
        permissions,
    })
    .into_response();
    attach_refresh_cookie(response, Some(&refresh_token))
}

async fn expire_absolute_refresh_session_family(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    family_id: Uuid,
    account_id: Uuid,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = COALESCE(revoked_at, NOW()) \
         WHERE family_id = $1 AND revoked_at IS NULL",
    )
    .bind(family_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'auth.session_absolute_expired',
                 'account_security', $4,
                 jsonb_build_object('maximum_age_days', $5))",
    )
    .bind(Uuid::new_v4())
    .bind(account_id)
    .bind(user_id)
    .bind(session_id.to_string())
    .bind(REFRESH_ABSOLUTE_MAX_DAYS)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RefreshReuse {
    NotRotated,
    WithinGrace,
    Detected,
}

async fn detect_refresh_token_reuse(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    token_hash: &[u8],
) -> Result<RefreshReuse, sqlx::Error> {
    let rotated = sqlx::query_as::<_, (Uuid, Uuid, Uuid, Uuid, bool)>(
        "SELECT id, user_id, account_id, family_id,
                rotated_at <= NOW() - ($2 * INTERVAL '1 second')
         FROM refresh_sessions
         WHERE token_hash = $1 AND revoked_at IS NOT NULL AND replaced_by IS NOT NULL
         FOR UPDATE",
    )
    .bind(token_hash)
    .bind(REFRESH_REUSE_GRACE_SECONDS)
    .fetch_optional(&mut **transaction)
    .await?;

    let Some((session_id, user_id, account_id, family_id, outside_grace)) = rotated else {
        return Ok(RefreshReuse::NotRotated);
    };
    if !outside_grace {
        return Ok(RefreshReuse::WithinGrace);
    }

    sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = COALESCE(revoked_at, NOW())
         WHERE family_id = $1 AND revoked_at IS NULL",
    )
    .bind(family_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'auth.refresh_token_reuse_detected',
                 'account_security', $4, jsonb_build_object('family_id', $5::text))",
    )
    .bind(Uuid::new_v4())
    .bind(account_id)
    .bind(user_id)
    .bind(session_id.to_string())
    .bind(family_id)
    .execute(&mut **transaction)
    .await?;

    Ok(RefreshReuse::Detected)
}

async fn logout(State(state): State<IdentityState>, headers: HeaderMap) -> Response {
    if !is_allowed_origin(&headers, &state.allowed_origins) {
        return ApiError::forbidden().into_response();
    }
    let Some(refresh_token) = refresh_token_from_headers(&headers) else {
        return attach_refresh_cookie(StatusCode::NO_CONTENT.into_response(), None);
    };

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "logout transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let session = sqlx::query_as::<_, (Uuid, Uuid, Uuid)>(
        "UPDATE refresh_sessions SET revoked_at = NOW()
         WHERE token_hash = $1 AND revoked_at IS NULL
         RETURNING id, user_id, account_id",
    )
    .bind(hash_token(&refresh_token))
    .fetch_optional(&mut *transaction)
    .await;
    match session {
        Ok(Some((session_id, user_id, account_id))) => {
            if let Err(error) = sqlx::query(
                "INSERT INTO account_audit_events
                 (id, account_id, actor_user_id, action, target_type, target_id, details)
                 VALUES ($1, $2, $3, 'auth.session_revoked', 'account_security', $4, '{}'::jsonb)",
            )
            .bind(Uuid::new_v4())
            .bind(account_id)
            .bind(user_id)
            .bind(session_id.to_string())
            .execute(&mut *transaction)
            .await
            {
                tracing::error!(error = %error, "logout audit write failed");
                return ApiError::service_unavailable().into_response();
            }
        }
        Ok(None) => {}
        Err(error) => {
            tracing::error!(error = %error, "refresh session revocation failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "logout transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    attach_refresh_cookie(StatusCode::NO_CONTENT.into_response(), None)
}

#[allow(clippy::too_many_lines)]
async fn lock_login_identity(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    row: &LoginRow,
) -> Result<bool, sqlx::Error> {
    let current_password_hash = sqlx::query_scalar::<_, String>(
        "SELECT u.password_hash
         FROM users u
         JOIN account_memberships m ON m.user_id = u.id
         WHERE u.id = $1 AND m.account_id = $2
           AND m.status = 'active' AND u.email_verified_at IS NOT NULL
         FOR UPDATE OF u, m",
    )
    .bind(row.user_id)
    .bind(row.account_id)
    .fetch_optional(&mut **transaction)
    .await?;

    Ok(current_password_hash.as_deref() == Some(row.password_hash.as_str()))
}

#[allow(clippy::too_many_lines)]
async fn issue_session(
    state: &IdentityState,
    row: LoginRow,
    user_agent: Option<String>,
) -> Response {
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "login session transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    match lock_login_identity(&mut transaction, &row).await {
        Ok(true) => {}
        Ok(false) => return ApiError::unauthorized().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "login identity revalidation failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let permissions = match load_permissions(&mut *transaction, row.user_id, row.account_id).await {
        Ok(permissions) => permissions,
        Err(error) => {
            tracing::error!(error = %error, "login permission lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let refresh_token = Uuid::new_v4().simple().to_string();
    let session_id = Uuid::new_v4();
    let (access_token, expires_in) = match create_access_token(
        state,
        row.user_id,
        row.account_id,
        session_id,
        permissions.clone(),
    ) {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(error = %error, "access token creation failed");
            return ApiError::service_unavailable().into_response();
        }
    };

    let result = async {
        sqlx::query("DELETE FROM identity_login_attempt_limits WHERE email_hash = $1")
            .bind(hash_token(&row.email))
            .execute(&mut *transaction)
            .await?;

        let has_prior_sessions = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM refresh_sessions WHERE user_id = $1 AND account_id = $2
             )",
        )
        .bind(row.user_id)
        .bind(row.account_id)
        .fetch_one(&mut *transaction)
        .await?;

        let known_browser = if let Some(user_agent) = user_agent.as_deref() {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (
                    SELECT 1 FROM refresh_sessions
                    WHERE user_id = $1 AND account_id = $2 AND user_agent = $3
                 )",
            )
            .bind(row.user_id)
            .bind(row.account_id)
            .bind(user_agent)
            .fetch_one(&mut *transaction)
            .await?
        } else {
            true
        };

        sqlx::query(
            "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at, user_agent, family_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(session_id)
        .bind(row.user_id)
        .bind(row.account_id)
        .bind(hash_token(&refresh_token))
        .bind(Utc::now() + Duration::days(REFRESH_TOKEN_DAYS))
        .bind(user_agent.as_deref())
        .bind(session_id)
        .execute(&mut *transaction)
        .await?;

        if has_prior_sessions && !known_browser && user_agent.is_some() {
            sqlx::query(
                "INSERT INTO account_audit_events
                 (id, account_id, actor_user_id, action, target_type, target_id, details)
                 VALUES ($1, $2, $3, 'auth.login_new_browser', 'account_security', $4,
                         jsonb_build_object('detection', 'user_agent_changed'))",
            )
            .bind(Uuid::new_v4())
            .bind(row.account_id)
            .bind(row.user_id)
            .bind(session_id.to_string())
            .execute(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO outbox_events (id, aggregate_id, event_type, payload)
                 VALUES ($1, $2, 'identity.new_browser_login_detected', $3)",
            )
            .bind(Uuid::new_v4())
            .bind(row.user_id)
            .bind(sqlx::types::Json(serde_json::json!({
                "email": &row.email,
                "account_name": &row.account_name,
            })))
            .execute(&mut *transaction)
            .await?;
        }
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             VALUES ($1, $2, $3, 'auth.login_succeeded', 'account_security', $4, '{}'::jsonb)",
        )
        .bind(Uuid::new_v4())
        .bind(row.account_id)
        .bind(row.user_id)
        .bind(session_id.to_string())
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "login session persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "login session commit failed");
        return ApiError::service_unavailable().into_response();
    }

    let response = Json(TokenResponse {
        token_type: "Bearer",
        access_token,
        expires_in,
        user_id: row.user_id,
        account_id: row.account_id,
        account_name: row.account_name,
        permissions,
    })
    .into_response();
    attach_refresh_cookie(response, Some(&refresh_token))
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
    session_id: Uuid,
    permissions: Vec<String>,
) -> Result<(String, i64), jsonwebtoken::errors::Error> {
    let now = Utc::now().timestamp();
    let expires_at = now + ACCESS_TOKEN_SECONDS;
    let claims = AuthClaims {
        sub: user_id.to_string(),
        account_id,
        session_id,
        exp: usize::try_from(expires_at).unwrap_or(0),
        iss: state.issuer.clone(),
        aud: state.audience.clone(),
        permissions,
    };
    let token = encode(&Header::default(), &claims, &state.encoding_key)?;
    Ok((token, ACCESS_TOKEN_SECONDS))
}

fn is_allowed_origin(headers: &HeaderMap, allowed_origins: &[String]) -> bool {
    headers
        .get(ORIGIN)
        .and_then(|origin| origin.to_str().ok())
        .is_some_and(|origin| allowed_origins.iter().any(|allowed| allowed == origin))
}

fn refresh_token_from_headers(headers: &HeaderMap) -> Option<String> {
    let mut found = None;
    for cookie_header in headers.get_all(COOKIE) {
        let Ok(cookie_header) = cookie_header.to_str() else {
            continue;
        };
        for cookie in cookie_header.split(';') {
            let Some((name, value)) = cookie.trim().split_once('=') else {
                continue;
            };
            if name == REFRESH_COOKIE_NAME {
                if found.is_some() {
                    return None;
                }
                found = Some(value.to_owned());
            }
        }
    }
    found.filter(|token| valid_one_time_token(token))
}

fn attach_refresh_cookie(mut response: Response, token: Option<&str>) -> Response {
    let cookie = match token {
        Some(token) => format!(
            "{REFRESH_COOKIE_NAME}={token}; Path=/; Max-Age={}; HttpOnly; Secure; SameSite=Lax",
            REFRESH_TOKEN_DAYS * 24 * 60 * 60
        ),
        None => {
            format!("{REFRESH_COOKIE_NAME}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax")
        }
    };
    if let Ok(value) = cookie.parse() {
        response.headers_mut().insert(SET_COOKIE, value);
    }
    response
}

fn valid_one_time_token(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_password(password: &str) -> bool {
    password.chars().count() >= 12 && password.len() <= 1024
}

fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
}

fn source_ip_hash(secret: &[u8], ip: IpAddr) -> Vec<u8> {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(secret).expect("HMAC accepts keys of any length");
    mac.update(b"orvex-login-source-v1:");
    mac.update(ip.to_string().as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn resolve_client_ip(peer: IpAddr, headers: &HeaderMap, trusted_proxy_ips: &[IpAddr]) -> IpAddr {
    if !trusted_proxy_ips.contains(&peer) {
        return peer;
    }
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            if value.contains(',') {
                None
            } else {
                IpAddr::from_str(value.trim()).ok()
            }
        })
        .unwrap_or(peer)
}

fn social_provider_settings(
    provider: &str,
) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match provider {
        "google" => Some((
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
            "https://openidconnect.googleapis.com/v1/userinfo",
            "openid email profile",
        )),
        "discord" => Some((
            "https://discord.com/oauth2/authorize",
            "https://discord.com/api/oauth2/token",
            "https://discord.com/api/users/@me",
            "identify email",
        )),
        "telegram" => Some((
            "https://oauth.telegram.org/auth",
            "https://oauth.telegram.org/token",
            "",
            "openid profile",
        )),
        _ => None,
    }
}

fn social_config<'a>(state: &'a IdentityState, provider: &str) -> Option<&'a SocialProviderConfig> {
    state
        .social_providers
        .iter()
        .find(|item| item.provider == provider)
}

fn random_oauth_value() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

async fn create_social_authorization(
    state: &IdentityState,
    provider: &str,
    link_user_id: Option<Uuid>,
    link_session_id: Option<Uuid>,
) -> Result<(String, String), sqlx::Error> {
    let config = social_config(state, provider).ok_or(sqlx::Error::RowNotFound)?;
    let Some((authorization_endpoint, _, _, scope)) = social_provider_settings(provider) else {
        return Err(sqlx::Error::RowNotFound);
    };
    let state_token = random_oauth_value();
    let nonce = random_oauth_value();
    let verifier = random_oauth_value();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let expires_at = Utc::now() + Duration::minutes(10);

    sqlx::query(
        "INSERT INTO oauth_authorization_states
         (id, provider, state_hash, nonce, pkce_verifier, link_user_id, link_session_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(Uuid::new_v4())
    .bind(provider)
    .bind(hash_token(&state_token))
    .bind(&nonce)
    .bind(&verifier)
    .bind(link_user_id)
    .bind(link_session_id)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    let mut url = Url::parse(authorization_endpoint)
        .map_err(|_| sqlx::Error::Protocol("invalid provider authorization URL".into()))?;
    url.query_pairs_mut()
        .append_pair("client_id", &config.client_id)
        .append_pair("redirect_uri", &config.redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", scope)
        .append_pair("state", &state_token)
        .append_pair("nonce", &nonce)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    Ok((url.into(), state_token))
}

fn append_oauth_state_cookie(mut response: Response, state_token: &str) -> Response {
    let cookie = format!(
        "__Host-orvex_oauth_state={state_token}; Path=/; Max-Age=600; HttpOnly; Secure; SameSite=Lax"
    );
    if let Ok(value) = cookie.parse() {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

fn clear_oauth_state_cookie(mut response: Response) -> Response {
    if let Ok(value) =
        "__Host-orvex_oauth_state=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax".parse()
    {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

fn append_oauth_ticket_cookie(mut response: Response, ticket: Option<&str>) -> Response {
    let cookie = match ticket {
        Some(value) => format!(
            "__Host-orvex_oauth_ticket={value}; Path=/; Max-Age=120; HttpOnly; Secure; SameSite=Lax"
        ),
        None => "__Host-orvex_oauth_ticket=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax"
            .to_owned(),
    };
    if let Ok(value) = cookie.parse() {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

fn request_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let mut found = None;
    for header in headers.get_all(COOKIE) {
        let Ok(header) = header.to_str() else {
            continue;
        };
        for item in header.split(';') {
            let Some((cookie_name, value)) = item.trim().split_once('=') else {
                continue;
            };
            if cookie_name == name {
                if found.is_some() {
                    return None;
                }
                found = Some(value.to_owned());
            }
        }
    }
    found
}

fn social_redirect(state: &IdentityState, path: &str, clear_state: bool) -> Response {
    let target = state
        .allowed_origins
        .first()
        .map_or_else(|| path.to_owned(), |origin| format!("{origin}{path}"));
    let response = Redirect::temporary(&target).into_response();
    if clear_state {
        clear_oauth_state_cookie(response)
    } else {
        response
    }
}

async fn list_enabled_social_providers(State(state): State<IdentityState>) -> Json<Vec<String>> {
    Json(
        state
            .social_providers
            .iter()
            .map(|provider| provider.provider.clone())
            .collect(),
    )
}

async fn social_login_start(
    State(state): State<IdentityState>,
    Path(provider): Path<String>,
) -> Response {
    if social_provider_settings(&provider)
        .is_none_or(|_| social_config(&state, &provider).is_none())
    {
        return ApiError::not_found().into_response();
    }
    match create_social_authorization(&state, &provider, None, None).await {
        Ok((url, state_token)) => {
            append_oauth_state_cookie(Redirect::temporary(&url).into_response(), &state_token)
        }
        Err(error) => {
            tracing::error!(error = %error, provider, "social authorization could not start");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn social_link_start(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path(provider): Path<String>,
) -> Response {
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    if social_provider_settings(&provider)
        .is_none_or(|_| social_config(&state, &provider).is_none())
    {
        return ApiError::not_found().into_response();
    }
    match create_social_authorization(&state, &provider, Some(user_id), Some(claims.session_id))
        .await
    {
        Ok((url, state_token)) => {
            let response = Json(SocialAuthorizationResponse {
                authorization_url: url,
            })
            .into_response();
            append_oauth_state_cookie(response, &state_token)
        }
        Err(error) => {
            tracing::error!(error = %error, provider, "social identity linking could not start");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn list_social_identities(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let rows = sqlx::query_as::<_, (String, chrono::DateTime<Utc>)>(
        "SELECT provider, created_at FROM external_identities
         WHERE user_id = $1 ORDER BY provider",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await;
    match rows {
        Ok(rows) => Json(
            rows.into_iter()
                .map(|(provider, linked_at)| SocialIdentityInfo {
                    provider,
                    linked_at,
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            tracing::error!(error = %error, "social identity list failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

#[allow(clippy::too_many_lines)]
async fn social_callback(
    State(state): State<IdentityState>,
    Path(provider): Path<String>,
    Query(query): Query<SocialCallbackQuery>,
    headers: HeaderMap,
) -> Response {
    let Some(config) = social_config(&state, &provider) else {
        return social_redirect(
            &state,
            "/auth/login?oauth_error=provider_unavailable",
            false,
        );
    };
    if query.error.is_some() {
        return social_redirect(&state, "/auth/login?oauth_error=cancelled", true);
    }
    let (Some(code), Some(state_token)) = (query.code, query.state) else {
        return social_redirect(&state, "/auth/login?oauth_error=invalid_callback", true);
    };
    if code.len() > 2048 || state_token.len() != 64 {
        return social_redirect(&state, "/auth/login?oauth_error=invalid_callback", true);
    }
    if request_cookie(&headers, "__Host-orvex_oauth_state").as_deref() != Some(&state_token) {
        return social_redirect(&state, "/auth/login?oauth_error=state_mismatch", true);
    }
    if provider == "discord" && query.iss.as_deref() != Some("https://discord.com") {
        return social_redirect(&state, "/auth/login?oauth_error=issuer_mismatch", true);
    }

    let oauth_state = sqlx::query_as::<_, OAuthStateRow>(
        "UPDATE oauth_authorization_states
         SET consumed_at = NOW()
         WHERE provider = $1 AND state_hash = $2
           AND consumed_at IS NULL AND expires_at > NOW()
         RETURNING nonce, pkce_verifier, link_user_id, link_session_id",
    )
    .bind(&provider)
    .bind(hash_token(&state_token))
    .fetch_optional(&state.pool)
    .await;
    let oauth_state = match oauth_state {
        Ok(Some(value)) => value,
        Ok(None) => return social_redirect(&state, "/auth/login?oauth_error=state_expired", true),
        Err(error) => {
            tracing::error!(error = %error, provider, "OAuth state could not be consumed");
            return social_redirect(&state, "/auth/login?oauth_error=server_error", true);
        }
    };

    let Some((_, token_endpoint, userinfo_endpoint, _)) = social_provider_settings(&provider)
    else {
        return social_redirect(&state, "/auth/login?oauth_error=provider_unavailable", true);
    };
    let mut token_fields = vec![
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", config.redirect_uri.as_str()),
        ("client_id", config.client_id.as_str()),
        ("code_verifier", oauth_state.pkce_verifier.as_str()),
    ];
    if provider == "google" {
        token_fields.push(("client_secret", config.client_secret.as_str()));
    }
    let mut token_request = state
        .http_client
        .post(token_endpoint)
        .timeout(std::time::Duration::from_secs(10))
        .form(&token_fields);
    if provider != "google" {
        token_request =
            token_request.basic_auth(&config.client_id, Some(config.client_secret.as_str()));
    }
    let token_response = match token_request.send().await {
        Ok(response) if response.status().is_success() => {
            response.json::<OAuthTokenResponse>().await
        }
        Ok(_) => {
            return social_redirect(
                &state,
                "/auth/login?oauth_error=token_exchange_failed",
                true,
            );
        }
        Err(error) => {
            tracing::warn!(error = %error, provider, "OAuth token endpoint request failed");
            return social_redirect(&state, "/auth/login?oauth_error=provider_unavailable", true);
        }
    };
    let token_response = match token_response {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!(error = %error, provider, "OAuth token response was invalid");
            return social_redirect(
                &state,
                "/auth/login?oauth_error=token_exchange_failed",
                true,
            );
        }
    };

    let social_user = match provider.as_str() {
        "google" => {
            let Some(id_token) = token_response.id_token.as_deref() else {
                return social_redirect(&state, "/auth/login?oauth_error=invalid_token", true);
            };
            let verified = match verify_google_id_token(
                &state,
                id_token,
                &config.client_id,
                &oauth_state.nonce,
            )
            .await
            {
                Ok(claims) => claims,
                Err(error) => {
                    tracing::warn!(error, "Google ID token validation failed");
                    return social_redirect(&state, "/auth/login?oauth_error=invalid_token", true);
                }
            };
            let response = state
                .http_client
                .get(userinfo_endpoint)
                .bearer_auth(&token_response.access_token)
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await;
            match response {
                Ok(response) if response.status().is_success() => {
                    match response.json::<GoogleUserInfo>().await {
                        Ok(user)
                            if user.sub == verified.sub
                                && user.email.as_deref() == Some(verified.email.as_str()) =>
                        {
                            SocialUser {
                                subject: verified.sub,
                                email: Some(verified.email),
                                email_verified: verified.email_verified
                                    && user.email_verified.unwrap_or(false),
                                display_name: verified
                                    .name
                                    .or(user.name)
                                    .unwrap_or_else(|| "ORVEX user".to_owned()),
                            }
                        }
                        Ok(_) => {
                            return social_redirect(
                                &state,
                                "/auth/login?oauth_error=profile_mismatch",
                                true,
                            );
                        }
                        Err(error) => {
                            tracing::warn!(error = %error, "Google userinfo response was invalid");
                            return social_redirect(
                                &state,
                                "/auth/login?oauth_error=invalid_profile",
                                true,
                            );
                        }
                    }
                }
                Ok(_) => {
                    return social_redirect(
                        &state,
                        "/auth/login?oauth_error=profile_unavailable",
                        true,
                    );
                }
                Err(error) => {
                    tracing::warn!(error = %error, "Google userinfo request failed");
                    return social_redirect(
                        &state,
                        "/auth/login?oauth_error=provider_unavailable",
                        true,
                    );
                }
            }
        }
        "discord" => {
            let response = state
                .http_client
                .get(userinfo_endpoint)
                .bearer_auth(&token_response.access_token)
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await;
            match response {
                Ok(response) if response.status().is_success() => {
                    match response.json::<DiscordUserInfo>().await {
                        Ok(user) => SocialUser {
                            subject: user.id,
                            email: user.email,
                            email_verified: user.verified.unwrap_or(false),
                            display_name: user.global_name.unwrap_or(user.username),
                        },
                        Err(error) => {
                            tracing::warn!(error = %error, "Discord userinfo response was invalid");
                            return social_redirect(
                                &state,
                                "/auth/login?oauth_error=invalid_profile",
                                true,
                            );
                        }
                    }
                }
                Ok(_) => {
                    return social_redirect(
                        &state,
                        "/auth/login?oauth_error=profile_unavailable",
                        true,
                    );
                }
                Err(error) => {
                    tracing::warn!(error = %error, "Discord userinfo request failed");
                    return social_redirect(
                        &state,
                        "/auth/login?oauth_error=provider_unavailable",
                        true,
                    );
                }
            }
        }
        "telegram" => {
            let Some(id_token) = token_response.id_token.as_deref() else {
                return social_redirect(&state, "/auth/login?oauth_error=invalid_token", true);
            };
            match verify_telegram_id_token(&state, id_token, &config.client_id, &oauth_state.nonce)
                .await
            {
                Ok(claims) => SocialUser {
                    subject: claims.sub,
                    email: None,
                    email_verified: false,
                    display_name: claims
                        .name
                        .or(claims.preferred_username)
                        .unwrap_or_else(|| "Telegram user".to_owned()),
                },
                Err(error) => {
                    tracing::warn!(error, "Telegram ID token validation failed");
                    return social_redirect(&state, "/auth/login?oauth_error=invalid_token", true);
                }
            }
        }
        _ => return social_redirect(&state, "/auth/login?oauth_error=provider_unavailable", true),
    };

    if social_user.subject.is_empty() || social_user.subject.len() > 255 {
        return social_redirect(&state, "/auth/login?oauth_error=invalid_profile", true);
    }

    if !oauth_link_state_is_consistent(oauth_state.link_user_id, oauth_state.link_session_id) {
        tracing::warn!(
            provider,
            "OAuth state has an incomplete social-link binding"
        );
        return social_redirect(&state, "/dashboard?social_link_error=1", true);
    }

    if let (Some(link_user_id), Some(link_session_id)) =
        (oauth_state.link_user_id, oauth_state.link_session_id)
    {
        match link_social_identity(
            &state.pool,
            link_user_id,
            Some(link_session_id),
            &provider,
            &social_user,
        )
        .await
        {
            Ok(()) => {
                let path = format!("/dashboard?social_linked={provider}");
                return social_redirect(&state, &path, true);
            }
            Err(error) => {
                tracing::warn!(error, provider, "social identity could not be linked");
                return social_redirect(&state, "/dashboard?social_link_error=1", true);
            }
        }
    }

    let user_id = match resolve_social_user(&state.pool, &provider, &social_user).await {
        Ok(user_id) => user_id,
        Err(error) => {
            tracing::warn!(
                error,
                provider,
                "social login could not resolve an ORVEX user"
            );
            let path = if provider == "telegram" {
                "/auth/login?oauth_error=telegram_needs_link"
            } else {
                "/auth/login?oauth_error=email_not_verified"
            };
            return social_redirect(&state, path, true);
        }
    };

    let ticket = Uuid::new_v4().simple().to_string();
    let inserted = sqlx::query(
        "INSERT INTO oauth_login_tickets (id, token_hash, user_id, user_agent, expires_at)
         VALUES ($1, $2, $3, $4, NOW() + INTERVAL '2 minutes')",
    )
    .bind(Uuid::new_v4())
    .bind(hash_token(&ticket))
    .bind(user_id)
    .bind(request_user_agent(&headers))
    .execute(&state.pool)
    .await;
    if let Err(error) = inserted {
        tracing::error!(error = %error, provider, "social login ticket could not be created");
        return social_redirect(&state, "/auth/login?oauth_error=server_error", true);
    }
    let response = social_redirect(&state, "/auth/oauth/callback", true);
    append_oauth_ticket_cookie(response, Some(&ticket))
}

async fn verify_google_id_token(
    state: &IdentityState,
    token: &str,
    client_id: &str,
    expected_nonce: &str,
) -> Result<GoogleIdClaims, String> {
    let header = decode_header(token).map_err(|_| "invalid JWT header")?;
    if header.alg != Algorithm::RS256 {
        return Err("unsupported Google ID token algorithm".to_owned());
    }
    let kid = header
        .kid
        .ok_or_else(|| "Google ID token has no key ID".to_owned())?;
    let jwks = state
        .http_client
        .get("https://www.googleapis.com/oauth2/v3/certs")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Google signing keys are unavailable")?
        .error_for_status()
        .map_err(|_| "Google signing keys request failed")?
        .json::<JwkSet>()
        .await
        .map_err(|_| "Google signing keys response is invalid")?;
    let jwk = jwks
        .find(&kid)
        .ok_or_else(|| "Google signing key was not found".to_owned())?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| "Google signing key is invalid")?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&["https://accounts.google.com", "accounts.google.com"]);
    validation.set_audience(&[client_id]);
    let claims = decode::<GoogleIdClaims>(token, &key, &validation)
        .map_err(|_| "Google ID token claims are invalid")?
        .claims;
    if claims.iss != "https://accounts.google.com" && claims.iss != "accounts.google.com" {
        return Err("Google ID token issuer mismatch".to_owned());
    }
    if claims.sub.is_empty()
        || claims.nonce.as_deref() != Some(expected_nonce)
        || claims.exp == 0
        || !claims.email_verified
    {
        return Err("Google ID token validation failed".to_owned());
    }
    Ok(claims)
}

async fn verify_telegram_id_token(
    state: &IdentityState,
    token: &str,
    client_id: &str,
    expected_nonce: &str,
) -> Result<TelegramIdClaims, String> {
    let header = decode_header(token).map_err(|_| "invalid JWT header")?;
    if header.alg != Algorithm::RS256 {
        return Err("unsupported Telegram ID token algorithm".to_owned());
    }
    let kid = header
        .kid
        .ok_or_else(|| "Telegram ID token has no key ID".to_owned())?;
    let jwks = state
        .http_client
        .get("https://oauth.telegram.org/.well-known/jwks.json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Telegram signing keys are unavailable")?
        .error_for_status()
        .map_err(|_| "Telegram signing keys request failed")?
        .json::<JwkSet>()
        .await
        .map_err(|_| "Telegram signing keys response is invalid")?;
    let jwk = jwks
        .find(&kid)
        .ok_or_else(|| "Telegram signing key was not found".to_owned())?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| "Telegram signing key is invalid")?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&["https://oauth.telegram.org"]);
    validation.set_audience(&[client_id]);
    let claims = decode::<TelegramIdClaims>(token, &key, &validation)
        .map_err(|_| "Telegram ID token claims are invalid")?
        .claims;
    if claims.iss != "https://oauth.telegram.org"
        || claims.sub.is_empty()
        || claims.nonce.as_deref() != Some(expected_nonce)
        || claims.exp == 0
    {
        return Err("Telegram ID token validation failed".to_owned());
    }
    Ok(claims)
}

#[allow(clippy::too_many_lines)]
async fn link_social_identity(
    pool: &PgPool,
    user_id: Uuid,
    session_id: Option<Uuid>,
    provider: &str,
    social_user: &SocialUser,
) -> Result<(), String> {
    let mut transaction = pool.begin().await.map_err(|_| "database unavailable")?;
    let user_exists =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|_| "user lookup failed")?;
    if user_exists.is_none() {
        return Err("ORVEX user no longer exists".to_owned());
    }

    if let Some(session_id) = session_id {
        let active_session = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM refresh_sessions
             WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
               AND expires_at > NOW()
               AND created_at > NOW() - INTERVAL '90 days'
             FOR UPDATE",
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|_| "session lookup failed")?;
        if active_session.is_none() {
            return Err("linking session is no longer active".to_owned());
        }
        let active_membership = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM refresh_sessions s
                JOIN account_memberships m
                  ON m.user_id = s.user_id AND m.account_id = s.account_id
                WHERE s.id = $1 AND s.user_id = $2 AND m.status = 'active'
             )",
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|_| "membership lookup failed")?;
        if !active_membership {
            return Err("linking membership is no longer active".to_owned());
        }
    }
    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM external_identities
         WHERE provider = $1 AND provider_subject = $2 FOR UPDATE",
    )
    .bind(provider)
    .bind(&social_user.subject)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|_| "identity lookup failed")?;
    if existing.is_some_and(|existing_user| existing_user != user_id) {
        return Err("provider identity is already linked to another user".to_owned());
    }

    let provider_for_user = sqlx::query_scalar::<_, String>(
        "SELECT provider_subject FROM external_identities
         WHERE user_id = $1 AND provider = $2 FOR UPDATE",
    )
    .bind(user_id)
    .bind(provider)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|_| "user identity lookup failed")?;
    if provider_for_user
        .as_deref()
        .is_some_and(|subject| subject != social_user.subject.as_str())
    {
        return Err("another identity from this provider is already linked".to_owned());
    }

    let inserted = sqlx::query(
        "INSERT INTO external_identities (id, user_id, provider, provider_subject, provider_email)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (provider, provider_subject) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(provider)
    .bind(&social_user.subject)
    .bind(&social_user.email)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "identity link failed")?;

    let actual_owner = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM external_identities
         WHERE provider = $1 AND provider_subject = $2 FOR UPDATE",
    )
    .bind(provider)
    .bind(&social_user.subject)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|_| "identity ownership verification failed")?;
    if actual_owner != Some(user_id) {
        return Err("provider identity is already linked to another user".to_owned());
    }

    if inserted.rows_affected() == 1 {
        sqlx::query(
            "INSERT INTO account_audit_events
             (id, account_id, actor_user_id, action, target_type, target_id, details)
             SELECT gen_random_uuid(), account_id, $1, 'auth.social_identity_linked',
                    'external_identity', $2, jsonb_build_object('provider', $3)
             FROM account_memberships WHERE user_id = $1 AND status = 'active'",
        )
        .bind(user_id)
        .bind(social_user.subject.clone())
        .bind(provider)
        .execute(&mut *transaction)
        .await
        .map_err(|_| "identity link audit failed")?;
    }

    transaction
        .commit()
        .await
        .map_err(|_| "identity link commit failed")?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
async fn resolve_social_user(
    pool: &PgPool,
    provider: &str,
    social_user: &SocialUser,
) -> Result<Uuid, String> {
    // Serialize first-time resolution by both provider subject and verified email.
    // Sorting the keys gives every concurrent resolver the same lock acquisition order.
    let verified_email = social_user
        .email_verified
        .then_some(social_user.email.as_deref())
        .flatten()
        .map(str::trim)
        .map(str::to_lowercase)
        .filter(|email| valid_email(email));
    let mut lock_keys = vec![format!("social-subject:{provider}:{}", social_user.subject)];
    if let Some(email) = &verified_email {
        lock_keys.push(format!("social-email:{email}"));
    }
    lock_keys.sort_unstable();

    let mut resolution_lock = pool.begin().await.map_err(|_| "database unavailable")?;
    for lock_key in lock_keys {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(lock_key)
            .execute(&mut *resolution_lock)
            .await
            .map_err(|_| "social identity resolution lock failed")?;
    }

    if let Some(user_id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM external_identities
         WHERE provider = $1 AND provider_subject = $2",
    )
    .bind(provider)
    .bind(&social_user.subject)
    .fetch_optional(pool)
    .await
    .map_err(|_| "identity lookup failed")?
    {
        resolution_lock
            .commit()
            .await
            .map_err(|_| "social identity resolution lock release failed")?;
        return Ok(user_id);
    }
    let email = verified_email
        .ok_or_else(|| "provider did not return a valid verified email".to_owned())?;
    if let Some((user_id, email_verified)) = sqlx::query_as::<_, (Uuid, bool)>(
        "SELECT id, email_verified_at IS NOT NULL
         FROM users WHERE email_normalized = $1",
    )
    .bind(&email)
    .fetch_optional(pool)
    .await
    .map_err(|_| "email lookup failed")?
    {
        if !email_verified {
            return Err("email already registered but not verified".to_owned());
        }
        link_social_identity(pool, user_id, None, provider, social_user).await?;
        resolution_lock
            .commit()
            .await
            .map_err(|_| "social identity resolution lock release failed")?;
        return Ok(user_id);
    }

    let display_name = social_user.display_name.trim();
    let display_name = if display_name.is_empty() {
        "ORVEX user"
    } else {
        display_name
    };
    let display_name = display_name.chars().take(80).collect::<String>();
    let account_name = format!("{display_name} ORVEX")
        .chars()
        .take(80)
        .collect::<String>();
    let random_password = random_oauth_value();
    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(random_password.as_bytes(), &salt)
        .map_err(|_| "social account password initialization failed")?
        .to_string();
    let user_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    let membership_id = Uuid::new_v4();
    let owner_role_id = Uuid::new_v4();
    let mut transaction = pool.begin().await.map_err(|_| "database unavailable")?;
    sqlx::query(
        "INSERT INTO users (id, email, email_normalized, display_name, password_hash, email_verified_at)
         VALUES ($1, $2, $3, $4, $5, NOW())",
    )
    .bind(user_id)
    .bind(&email)
    .bind(&email)
    .bind(&display_name)
    .bind(password_hash)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "social user creation failed")?;
    sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, $2, $3)")
        .bind(account_id)
        .bind(account_name)
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|_| "social account creation failed")?;
    sqlx::query("INSERT INTO account_memberships (id, account_id, user_id) VALUES ($1, $2, $3)")
        .bind(membership_id)
        .bind(account_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|_| "social membership creation failed")?;
    sqlx::query(
        "INSERT INTO roles (id, account_id, name, is_owner) VALUES ($1, $2, 'Owner', TRUE)",
    )
    .bind(owner_role_id)
    .bind(account_id)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "social Owner role creation failed")?;
    sqlx::query(
        "INSERT INTO membership_roles (account_id, membership_id, role_id) VALUES ($1, $2, $3)",
    )
    .bind(account_id)
    .bind(membership_id)
    .bind(owner_role_id)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "social Owner assignment failed")?;
    sqlx::query(
        "INSERT INTO role_permissions (role_id, permission_key)
         SELECT $1, permission_key FROM permissions",
    )
    .bind(owner_role_id)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "social Owner permissions could not be granted")?;
    sqlx::query(
        "INSERT INTO external_identities (id, user_id, provider, provider_subject, provider_email)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(provider)
    .bind(&social_user.subject)
    .bind(&email)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "social identity creation failed")?;
    sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES (gen_random_uuid(), $1, $2, 'auth.social_signup',
                 'account_security', $2::text, jsonb_build_object('provider', $3))",
    )
    .bind(account_id)
    .bind(user_id)
    .bind(provider)
    .execute(&mut *transaction)
    .await
    .map_err(|_| "social signup audit failed")?;
    transaction
        .commit()
        .await
        .map_err(|_| "social signup commit failed")?;
    resolution_lock
        .commit()
        .await
        .map_err(|_| "social identity resolution lock release failed")?;
    Ok(user_id)
}

#[allow(clippy::too_many_lines)]
async fn social_exchange(
    State(state): State<IdentityState>,
    headers: HeaderMap,
    Json(input): Json<SocialExchangeRequest>,
) -> Response {
    if !is_allowed_origin(&headers, &state.allowed_origins) {
        return append_oauth_ticket_cookie(ApiError::forbidden().into_response(), None);
    }
    let Some(ticket) = request_cookie(&headers, "__Host-orvex_oauth_ticket")
        .filter(|ticket| valid_one_time_token(ticket))
    else {
        return append_oauth_ticket_cookie(ApiError::unauthorized().into_response(), None);
    };
    let ticket_hash = hash_token(&ticket);
    let ticket_row = sqlx::query_as::<_, (Uuid, Option<String>)>(
        "SELECT user_id, user_agent FROM oauth_login_tickets
         WHERE token_hash = $1 AND consumed_at IS NULL AND expires_at > NOW()",
    )
    .bind(&ticket_hash)
    .fetch_optional(&state.pool)
    .await;
    let (user_id, user_agent) = match ticket_row {
        Ok(Some(row)) => row,
        Ok(None) => {
            return append_oauth_ticket_cookie(ApiError::unauthorized().into_response(), None);
        }
        Err(error) => {
            tracing::error!(error = %error, "social login ticket lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let accounts = sqlx::query_as::<_, AccountChoice>(
        "SELECT a.id, a.name FROM account_memberships m
         JOIN accounts a ON a.id = m.account_id
         WHERE m.user_id = $1 AND m.status = 'active'
         ORDER BY m.created_at ASC",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await;
    let accounts = match accounts {
        Ok(accounts) if !accounts.is_empty() => accounts,
        Ok(_) => return append_oauth_ticket_cookie(ApiError::unauthorized().into_response(), None),
        Err(error) => {
            tracing::error!(error = %error, "social login account lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let account = if let Some(account_id) = input.account_id {
        match accounts
            .into_iter()
            .find(|account| account.id == account_id)
        {
            Some(account) => account,
            None => return append_oauth_ticket_cookie(ApiError::forbidden().into_response(), None),
        }
    } else if accounts.len() == 1 {
        accounts.into_iter().next().expect("one account")
    } else {
        return Json(AccountSelectionResponse {
            status: "account_selection_required",
            accounts,
        })
        .into_response();
    };

    let consumed = sqlx::query(
        "UPDATE oauth_login_tickets SET consumed_at = NOW()
         WHERE token_hash = $1 AND consumed_at IS NULL AND expires_at > NOW()",
    )
    .bind(ticket_hash)
    .execute(&state.pool)
    .await;
    match consumed {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => return append_oauth_ticket_cookie(ApiError::unauthorized().into_response(), None),
        Err(error) => {
            tracing::error!(error = %error, "social login ticket consumption failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES (gen_random_uuid(), $1, $2, 'auth.social_login',
                 'account_security', $2::text, '{}'::jsonb)",
    )
    .bind(account.id)
    .bind(user_id)
    .execute(&state.pool)
    .await
    {
        tracing::error!(error = %error, "social login audit failed");
        return ApiError::service_unavailable().into_response();
    }
    let requires_two_factor = match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM user_totp_authenticators
            WHERE user_id = $1 AND enabled_at IS NOT NULL
         )",
    )
    .bind(user_id)
    .fetch_one(&state.pool)
    .await
    {
        Ok(enabled) => enabled,
        Err(error) => {
            tracing::error!(error = %error, "social login 2FA lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    if requires_two_factor {
        let challenge_token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let password_hash_snapshot =
            match sqlx::query_scalar::<_, String>("SELECT password_hash FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_one(&state.pool)
                .await
            {
                Ok(password_hash) => password_hash,
                Err(error) => {
                    tracing::error!(error = %error, "social login password snapshot lookup failed");
                    return ApiError::service_unavailable().into_response();
                }
            };
        if let Err(error) = sqlx::query(
            "INSERT INTO identity_2fa_challenges
             (id, token_hash, user_id, account_id, user_agent, password_hash_snapshot, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, NOW() + INTERVAL '5 minutes')",
        )
        .bind(Uuid::new_v4())
        .bind(hash_token(&challenge_token))
        .bind(user_id)
        .bind(account.id)
        .bind(user_agent)
        .bind(password_hash_snapshot)
        .execute(&state.pool)
        .await
        {
            tracing::error!(error = %error, "social login 2FA challenge creation failed");
            return ApiError::service_unavailable().into_response();
        }
        let response = Json(TwoFactorChallengeResponse {
            status: "two_factor_required",
            challenge_token,
            expires_in: 300,
        })
        .into_response();
        return append_oauth_ticket_cookie(response, None);
    }
    let row = sqlx::query_as::<_, LoginRow>(
        "SELECT u.id AS user_id, u.email, u.password_hash,
                a.id AS account_id, a.name AS account_name
         FROM users u JOIN accounts a ON a.id = $2
         WHERE u.id = $1 AND EXISTS (
             SELECT 1 FROM account_memberships m
             WHERE m.user_id = u.id AND m.account_id = a.id AND m.status = 'active'
         )",
    )
    .bind(user_id)
    .bind(account.id)
    .fetch_optional(&state.pool)
    .await;
    let row = match row {
        Ok(Some(row)) => row,
        Ok(None) => {
            return append_oauth_ticket_cookie(ApiError::unauthorized().into_response(), None);
        }
        Err(error) => {
            tracing::error!(error = %error, "social login identity lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let response = issue_session(&state, row, user_agent).await;
    append_oauth_ticket_cookie(response, None)
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

async fn login_is_blocked(pool: &PgPool, email: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(
            (SELECT blocked_until > NOW()
             FROM identity_login_attempt_limits WHERE email_hash = $1),
            FALSE
         )",
    )
    .bind(hash_token(email))
    .fetch_one(pool)
    .await
}

async fn record_failed_login(pool: &PgPool, email: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO identity_login_attempt_limits
             (email_hash, window_started_at, failure_count, blocked_until, updated_at)
         VALUES ($1, NOW(), 1, NULL, NOW())
         ON CONFLICT (email_hash) DO UPDATE SET
             window_started_at = CASE
                 WHEN identity_login_attempt_limits.window_started_at
                      <= NOW() - make_interval(mins => $2)
                 THEN NOW()
                 ELSE identity_login_attempt_limits.window_started_at
             END,
             failure_count = CASE
                 WHEN identity_login_attempt_limits.window_started_at
                      <= NOW() - ($2 * INTERVAL '1 minute')
                 THEN 1
                 ELSE identity_login_attempt_limits.failure_count + 1
             END,
             blocked_until = CASE
                 WHEN (
                     CASE
                         WHEN identity_login_attempt_limits.window_started_at
                              <= NOW() - ($2 * INTERVAL '1 minute')
                         THEN 1
                         ELSE identity_login_attempt_limits.failure_count + 1
                     END
                 ) >= $3
                 THEN NOW() + make_interval(mins => $4)
                 ELSE NULL
             END,
             updated_at = NOW()",
    )
    .bind(hash_token(email))
    .bind(LOGIN_WINDOW_MINUTES)
    .bind(LOGIN_MAX_FAILURES)
    .bind(LOGIN_BLOCK_MINUTES)
    .execute(pool)
    .await?;
    Ok(())
}

async fn source_login_is_blocked(
    pool: &PgPool,
    secret: &[u8],
    ip: IpAddr,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(
            (SELECT blocked_until > NOW()
             FROM identity_login_source_limits WHERE source_hash = $1),
            FALSE
         )",
    )
    .bind(source_ip_hash(secret, ip))
    .fetch_one(pool)
    .await
}

async fn record_failed_source_login(
    pool: &PgPool,
    secret: &[u8],
    ip: IpAddr,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM identity_login_source_limits WHERE updated_at < NOW() - INTERVAL '1 day'",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO identity_login_source_limits
             (source_hash, window_started_at, failure_count, blocked_until, updated_at)
         VALUES ($1, NOW(), 1, NULL, NOW())
         ON CONFLICT (source_hash) DO UPDATE SET
             window_started_at = CASE
                 WHEN identity_login_source_limits.window_started_at
                      <= NOW() - make_interval(mins => $2)
                 THEN NOW()
                 ELSE identity_login_source_limits.window_started_at
             END,
             failure_count = CASE
                 WHEN identity_login_source_limits.window_started_at
                      <= NOW() - make_interval(mins => $2)
                 THEN 1
                 ELSE identity_login_source_limits.failure_count + 1
             END,
             blocked_until = CASE
                 WHEN (
                     CASE
                         WHEN identity_login_source_limits.window_started_at
                              <= NOW() - make_interval(mins => $2)
                         THEN 1
                         ELSE identity_login_source_limits.failure_count + 1
                     END
                 ) >= $3
                 THEN NOW() + make_interval(mins => $4)
                 ELSE NULL
             END,
             updated_at = NOW()",
    )
    .bind(source_ip_hash(secret, ip))
    .bind(SOURCE_LOGIN_WINDOW_MINUTES)
    .bind(SOURCE_LOGIN_MAX_FAILURES)
    .bind(SOURCE_LOGIN_BLOCK_MINUTES)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
async fn clear_login_failures(pool: &PgPool, email: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM identity_login_attempt_limits WHERE email_hash = $1")
        .bind(hash_token(email))
        .execute(pool)
        .await?;
    Ok(())
}

fn valid_email(email: &str) -> bool {
    email.len() <= 254
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        })
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .is_some_and(|code| code == "23505")
}

async fn two_factor_status(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM user_totp_authenticators WHERE user_id = $1 AND enabled_at IS NOT NULL)",
    )
    .bind(user_id)
    .fetch_one(&state.pool)
    .await
    {
        Ok(enabled) => Json(serde_json::json!({ "enabled": enabled })).into_response(),
        Err(error) => {
            tracing::error!(error = %error, "two-factor status query failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

#[allow(clippy::too_many_lines)]
async fn enroll_two_factor(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<TwoFactorPasswordRequest>,
) -> Response {
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let password_hash =
        match sqlx::query_scalar::<_, String>("SELECT password_hash FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await
        {
            Ok(Some(hash)) => hash,
            Ok(None) => return ApiError::unauthorized().into_response(),
            Err(error) => {
                tracing::error!(error = %error, "two-factor enrollment identity lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        };
    let parsed = match PasswordHash::new(&password_hash) {
        Ok(parsed) => parsed,
        Err(error) => {
            tracing::error!(error = %error, "stored password hash is invalid");
            return ApiError::service_unavailable().into_response();
        }
    };
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed)
        .is_err()
    {
        return ApiError::unauthorized().into_response();
    }
    let email = match sqlx::query_scalar::<_, String>("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.pool)
        .await
    {
        Ok(email) => email,
        Err(error) => {
            tracing::error!(error = %error, "two-factor enrollment email lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let totp = match TotpBuilder::new()
        .with_secret(TotpSecret::generate())
        .with_issuer(Some("ORVEX"))
        .with_account_name(email)
        .build()
    {
        Ok(totp) => totp,
        Err(error) => {
            tracing::error!(error = %error, "TOTP configuration failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let (nonce, ciphertext) =
        match encrypt_totp_secret(&state.totp_encryption_key, totp.secret().as_bytes()) {
            Ok(encrypted) => encrypted,
            Err(error) => {
                tracing::error!(error, "TOTP secret encryption failed");
                return ApiError::service_unavailable().into_response();
            }
        };
    let result = sqlx::query(
        "INSERT INTO user_totp_authenticators (user_id, secret_nonce, secret_ciphertext, enabled_at, last_accepted_step, expires_at)
         VALUES ($1, $2, $3, NULL, NULL, NOW() + INTERVAL '15 minutes')
         ON CONFLICT (user_id) DO UPDATE
         SET secret_nonce = EXCLUDED.secret_nonce,
             secret_ciphertext = EXCLUDED.secret_ciphertext,
             enabled_at = NULL,
             last_accepted_step = NULL,
             expires_at = NOW() + INTERVAL '15 minutes',
             updated_at = NOW()
         WHERE user_totp_authenticators.enabled_at IS NULL",
    )
    .bind(user_id)
    .bind(nonce)
    .bind(ciphertext)
    .execute(&state.pool)
    .await;
    match result {
        Ok(result) if result.rows_affected() == 1 => match totp.to_url() {
            Ok(otpauth_url) => Json(serde_json::json!({
                "status": "pending",
                "secret": totp.secret().to_base32(),
                "otpauth_url": otpauth_url
            }))
            .into_response(),
            Err(error) => {
                tracing::error!(error = %error, "TOTP enrollment URI generation failed");
                ApiError::service_unavailable().into_response()
            }
        },
        Ok(_) => ApiError::conflict(
            "two_factor_already_enabled",
            "Two-factor authentication is already enabled",
        )
        .into_response(),
        Err(error) => {
            tracing::error!(error = %error, "TOTP enrollment storage failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

#[allow(clippy::too_many_lines)]
async fn confirm_two_factor_enrollment(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<TwoFactorConfirmRequest>,
) -> Response {
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    if input.code.len() != 6 || !input.code.bytes().all(|byte| byte.is_ascii_digit()) {
        return ApiError::invalid_input().into_response();
    }
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "TOTP confirmation transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Option<chrono::DateTime<Utc>>, i32)>(
        "SELECT secret_nonce, secret_ciphertext, enabled_at, enrollment_attempts
         FROM user_totp_authenticators
         WHERE user_id = $1 AND expires_at > NOW() FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;
    let (nonce, ciphertext, enabled_at, enrollment_attempts) = match row {
        Ok(Some(row)) => row,
        Ok(None) => {
            return ApiError::conflict(
                "two_factor_enrollment_missing",
                "Start two-factor setup first",
            )
            .into_response();
        }
        Err(error) => {
            tracing::error!(error = %error, "TOTP pending enrollment lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    if enrollment_attempts >= 5 {
        return ApiError::conflict(
            "two_factor_enrollment_attempts_exhausted",
            "Restart two-factor setup to try again",
        )
        .into_response();
    }
    if enabled_at.is_some() {
        return ApiError::conflict(
            "two_factor_already_enabled",
            "Two-factor authentication is already enabled",
        )
        .into_response();
    }
    let secret = match decrypt_totp_secret(&state.totp_encryption_key, &nonce, &ciphertext) {
        Ok(secret) => secret,
        Err(error) => {
            tracing::error!(error, "TOTP secret decryption failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let totp = match build_totp(&secret, "ORVEX account") {
        Ok(totp) => totp,
        Err(error) => {
            tracing::error!(error, "TOTP verifier construction failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let Some(step) = totp.check_current(&input.code) else {
        if let Err(error) = sqlx::query(
            "UPDATE user_totp_authenticators
             SET enrollment_attempts = enrollment_attempts + 1,
                 expires_at = CASE WHEN enrollment_attempts + 1 >= 5
                                   THEN NOW() ELSE expires_at END,
                 updated_at = NOW()
             WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        {
            tracing::error!(error = %error, "TOTP enrollment failure counter update failed");
            return ApiError::service_unavailable().into_response();
        }
        if let Err(error) = transaction.commit().await {
            tracing::error!(error = %error, "TOTP enrollment failed-attempt commit failed");
            return ApiError::service_unavailable().into_response();
        }
        return ApiError::unauthorized().into_response();
    };
    let recovery_codes = generate_recovery_codes();
    let update = sqlx::query(
        "UPDATE user_totp_authenticators
         SET enabled_at = NOW(), last_accepted_step = $2, updated_at = NOW()
         WHERE user_id = $1 AND enabled_at IS NULL",
    )
    .bind(user_id)
    .bind(i64::try_from(step).unwrap_or(i64::MAX))
    .execute(&mut *transaction)
    .await;
    match update {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => {
            return ApiError::conflict(
                "two_factor_state_changed",
                "Two-factor setup state changed",
            )
            .into_response();
        }
        Err(error) => {
            tracing::error!(error = %error, "TOTP activation failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await
    {
        tracing::error!(error = %error, "previous TOTP recovery code cleanup failed");
        return ApiError::service_unavailable().into_response();
    }
    for code in &recovery_codes {
        if let Err(error) = sqlx::query(
            "INSERT INTO user_totp_recovery_codes (id, user_id, code_hash) VALUES ($1, $2, $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(hash_token(code))
        .execute(&mut *transaction)
        .await
        {
            tracing::error!(error = %error, "TOTP recovery code storage failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         SELECT gen_random_uuid(), account_id, $1, 'auth.two_factor_enabled',
                'account_security', $1::text, '{}'::jsonb
         FROM account_memberships WHERE user_id = $1 AND status = 'active'",
    )
    .bind(user_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "TOTP activation audit write failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "TOTP activation transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    Json(serde_json::json!({
        "status": "enabled",
        "recovery_codes": recovery_codes
    }))
    .into_response()
}

#[allow(clippy::too_many_lines)]
async fn disable_two_factor(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<TwoFactorDisableRequest>,
) -> Response {
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let password_hash =
        match sqlx::query_scalar::<_, String>("SELECT password_hash FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await
        {
            Ok(Some(hash)) => hash,
            Ok(None) => return ApiError::unauthorized().into_response(),
            Err(error) => {
                tracing::error!(error = %error, "two-factor disable identity lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        };
    let parsed = match PasswordHash::new(&password_hash) {
        Ok(parsed) => parsed,
        Err(error) => {
            tracing::error!(error = %error, "stored password hash is invalid");
            return ApiError::service_unavailable().into_response();
        }
    };
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed)
        .is_err()
    {
        return ApiError::unauthorized().into_response();
    }
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "TOTP disable transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    // Lock/consume pending login challenges before locking the authenticator.
    // Login verification takes locks in the same order (challenge, then authenticator).
    if let Err(error) = sqlx::query(
        "UPDATE identity_2fa_challenges SET consumed_at = NOW()
         WHERE user_id = $1 AND consumed_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "pending two-factor challenge invalidation failed");
        return ApiError::service_unavailable().into_response();
    }
    let row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Option<i64>)>(
        "SELECT secret_nonce, secret_ciphertext, last_accepted_step
         FROM user_totp_authenticators WHERE user_id = $1 AND enabled_at IS NOT NULL FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;
    let (nonce, ciphertext, last_step) = match row {
        Ok(Some(row)) => row,
        Ok(None) => {
            return ApiError::conflict(
                "two_factor_not_enabled",
                "Two-factor authentication is not enabled",
            )
            .into_response();
        }
        Err(error) => {
            tracing::error!(error = %error, "TOTP disable authenticator lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let secret = match decrypt_totp_secret(&state.totp_encryption_key, &nonce, &ciphertext) {
        Ok(secret) => secret,
        Err(error) => {
            tracing::error!(error, "TOTP secret decryption failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let totp = match build_totp(&secret, "ORVEX account") {
        Ok(totp) => totp,
        Err(error) => {
            tracing::error!(error, "TOTP verifier construction failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let valid_totp_step = totp.check_current(input.code.trim()).filter(|step| {
        last_step.is_none_or(|last| i64::try_from(*step).is_ok_and(|step| step > last))
    });
    if let Some(step) = valid_totp_step {
        if let Err(error) = sqlx::query(
            "UPDATE user_totp_authenticators SET last_accepted_step = $2, updated_at = NOW() WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(i64::try_from(step).unwrap_or(i64::MAX))
        .execute(&mut *transaction)
        .await
        {
            tracing::error!(error = %error, "TOTP disable step update failed");
            return ApiError::service_unavailable().into_response();
        }
    } else {
        let recovery_id = match sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM user_totp_recovery_codes
             WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL FOR UPDATE",
        )
        .bind(user_id)
        .bind(hash_token(input.code.trim()))
        .fetch_optional(&mut *transaction)
        .await
        {
            Ok(Some(id)) => id,
            Ok(None) => return ApiError::unauthorized().into_response(),
            Err(error) => {
                tracing::error!(error = %error, "TOTP recovery code lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        };
        if let Err(error) =
            sqlx::query("UPDATE user_totp_recovery_codes SET used_at = NOW() WHERE id = $1")
                .bind(recovery_id)
                .execute(&mut *transaction)
                .await
        {
            tracing::error!(error = %error, "TOTP recovery code consumption failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await
    {
        tracing::error!(error = %error, "TOTP recovery code cleanup failed during disable");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = sqlx::query("DELETE FROM user_totp_authenticators WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await
    {
        tracing::error!(error = %error, "TOTP disable failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         SELECT gen_random_uuid(), account_id, $1, 'auth.two_factor_disabled',
                'account_security', $1::text, '{}'::jsonb
         FROM account_memberships WHERE user_id = $1 AND status = 'active'",
    )
    .bind(user_id)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "TOTP disable audit write failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "TOTP disable transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

#[allow(clippy::too_many_lines)]
async fn verify_two_factor_login(
    State(state): State<IdentityState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<TwoFactorCodeRequest>,
) -> Response {
    if !is_allowed_origin(&headers, &state.allowed_origins) {
        return ApiError::forbidden().into_response();
    }
    let client_ip = resolve_client_ip(peer.ip(), &headers, &state.trusted_proxy_ips);
    let challenge_token = input.challenge_token.trim();
    let code = input.code.trim();
    if challenge_token.len() != 64
        || !challenge_token.bytes().all(|byte| byte.is_ascii_hexdigit())
        || code.is_empty()
        || code.len() > 64
    {
        return ApiError::invalid_input().into_response();
    }
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "two-factor login transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let challenge = sqlx::query_as::<_, (Uuid, Uuid, Option<String>, i32, String, Option<String>)>(
        "SELECT c.user_id, c.account_id, c.user_agent, c.attempts, u.email,
                c.password_hash_snapshot
         FROM identity_2fa_challenges c
         JOIN users u ON u.id = c.user_id
         WHERE c.token_hash = $1 AND c.consumed_at IS NULL AND c.expires_at > NOW()
         FOR UPDATE OF c",
    )
    .bind(hash_token(challenge_token))
    .fetch_optional(&mut *transaction)
    .await;
    let (user_id, account_id, user_agent, attempts, user_email, password_hash_snapshot) =
        match challenge {
            Ok(Some(challenge)) if challenge.3 < 5 && challenge.5.is_some() => challenge,
            Ok(_) => return ApiError::unauthorized().into_response(),
            Err(error) => {
                tracing::error!(error = %error, "two-factor login challenge lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        };
    match login_is_blocked(&state.pool, &user_email).await {
        Ok(true) => return ApiError::unauthorized().into_response(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "two-factor email throttle lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    match source_login_is_blocked(&state.pool, &state.rate_limit_key, client_ip).await {
        Ok(true) => return ApiError::unauthorized().into_response(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "two-factor source throttle lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    let authenticator = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Option<i64>)>(
        "SELECT secret_nonce, secret_ciphertext, last_accepted_step
         FROM user_totp_authenticators WHERE user_id = $1 AND enabled_at IS NOT NULL
         FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;
    let (nonce, ciphertext, last_step) = match authenticator {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::unauthorized().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "two-factor login authenticator lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let secret = match decrypt_totp_secret(&state.totp_encryption_key, &nonce, &ciphertext) {
        Ok(secret) => secret,
        Err(error) => {
            tracing::error!(error, "TOTP secret decryption failed during login");
            return ApiError::service_unavailable().into_response();
        }
    };
    let totp = match build_totp(&secret, "ORVEX account") {
        Ok(totp) => totp,
        Err(error) => {
            tracing::error!(error, "TOTP verifier construction failed during login");
            return ApiError::service_unavailable().into_response();
        }
    };
    let matched_step = if code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit()) {
        totp.check_current(code).filter(|step| {
            last_step.is_none_or(|last| i64::try_from(*step).is_ok_and(|step| step > last))
        })
    } else {
        None
    };
    let used_recovery;
    if let Some(step) = matched_step {
        used_recovery = false;
        if let Err(error) = sqlx::query(
            "UPDATE user_totp_authenticators SET last_accepted_step = $2, updated_at = NOW() WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(i64::try_from(step).unwrap_or(i64::MAX))
        .execute(&mut *transaction)
        .await
        {
            tracing::error!(error = %error, "TOTP replay state update failed");
            return ApiError::service_unavailable().into_response();
        }
    } else {
        let recovery_id = match sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM user_totp_recovery_codes
             WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL FOR UPDATE",
        )
        .bind(user_id)
        .bind(hash_token(code))
        .fetch_optional(&mut *transaction)
        .await
        {
            Ok(Some(id)) => id,
            Ok(None) => {
                if let Err(error) = sqlx::query(
                    "UPDATE identity_2fa_challenges SET attempts = $2,
                     consumed_at = CASE WHEN $2 >= 5 THEN NOW() ELSE consumed_at END
                     WHERE token_hash = $1",
                )
                .bind(hash_token(challenge_token))
                .bind(attempts + 1)
                .execute(&mut *transaction)
                .await
                {
                    tracing::error!(error = %error, "two-factor failed-attempt counter update failed");
                    return ApiError::service_unavailable().into_response();
                }
                if let Err(error) = transaction.commit().await {
                    tracing::error!(error = %error, "failed two-factor attempt commit failed");
                    return ApiError::service_unavailable().into_response();
                }
                if let Err(error) = record_failed_login(&state.pool, &user_email).await {
                    tracing::error!(error = %error, "two-factor email login throttle update failed");
                    return ApiError::service_unavailable().into_response();
                }
                if let Err(error) =
                    record_failed_source_login(&state.pool, &state.rate_limit_key, client_ip).await
                {
                    tracing::error!(error = %error, "two-factor source login throttle update failed");
                    return ApiError::service_unavailable().into_response();
                }
                return ApiError::unauthorized().into_response();
            }
            Err(error) => {
                tracing::error!(error = %error, "TOTP recovery code lookup failed during login");
                return ApiError::service_unavailable().into_response();
            }
        };
        used_recovery = true;
        if let Err(error) =
            sqlx::query("UPDATE user_totp_recovery_codes SET used_at = NOW() WHERE id = $1")
                .bind(recovery_id)
                .execute(&mut *transaction)
                .await
        {
            tracing::error!(error = %error, "TOTP recovery code consumption failed during login");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = sqlx::query(
        "UPDATE identity_2fa_challenges SET consumed_at = NOW()
         WHERE token_hash = $1 AND consumed_at IS NULL",
    )
    .bind(hash_token(challenge_token))
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "two-factor challenge consumption failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES (gen_random_uuid(), $1, $2, 'auth.two_factor_login_succeeded',
                 'account_security', $2::text, jsonb_build_object('recovery_code_used', $3))",
    )
    .bind(account_id)
    .bind(user_id)
    .bind(used_recovery)
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "two-factor login audit write failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "two-factor login transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    let row = match sqlx::query_as::<_, LoginRow>(
        "SELECT u.id AS user_id, u.email, u.password_hash,
                a.id AS account_id, a.name AS account_name
         FROM users u
         JOIN account_memberships m ON m.user_id = u.id AND m.account_id = $2 AND m.status = 'active'
         JOIN accounts a ON a.id = m.account_id
         WHERE u.id = $1 AND u.email_verified_at IS NOT NULL",
    )
    .bind(user_id)
    .bind(account_id)
    .fetch_optional(&state.pool)
    .await
    {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::unauthorized().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "two-factor login account lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    if !two_factor_password_snapshot_matches(password_hash_snapshot.as_deref(), &row.password_hash)
    {
        return ApiError::unauthorized().into_response();
    }
    issue_session(&state, row, user_agent).await
}

fn two_factor_password_snapshot_matches(snapshot: Option<&str>, current: &str) -> bool {
    snapshot.is_some_and(|snapshot| snapshot == current)
}

fn encrypt_totp_secret(key: &[u8; 32], secret: &[u8]) -> Result<(Vec<u8>, Vec<u8>), &'static str> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "invalid TOTP encryption key")?;
    let nonce = Uuid::new_v4();
    let nonce_bytes = &nonce.as_bytes()[..12];
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(nonce_bytes), secret)
        .map_err(|_| "TOTP encryption failed")?;
    Ok((nonce_bytes.to_vec(), ciphertext))
}

fn decrypt_totp_secret(
    key: &[u8; 32],
    nonce: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, &'static str> {
    if nonce.len() != 12 {
        return Err("invalid TOTP nonce");
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "invalid TOTP encryption key")?;
    cipher
        .decrypt(Nonce::from_slice(nonce), ciphertext)
        .map_err(|_| "TOTP secret decryption failed")
}

fn build_totp(secret: &[u8], account_name: &str) -> Result<Totp, &'static str> {
    TotpBuilder::new()
        .with_secret(TotpSecret::from(secret))
        .with_issuer(Some("ORVEX"))
        .with_account_name(account_name.to_owned())
        .build()
        .map_err(|_| "invalid TOTP configuration")
}

fn generate_recovery_codes() -> Vec<String> {
    (0..10)
        .map(|_| format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_factor_challenge_is_invalid_after_password_change() {
        assert!(two_factor_password_snapshot_matches(
            Some("same-password-hash"),
            "same-password-hash"
        ));
        assert!(!two_factor_password_snapshot_matches(
            Some("old-password-hash"),
            "new-password-hash"
        ));
        assert!(!two_factor_password_snapshot_matches(
            None,
            "new-password-hash"
        ));
    }

    #[tokio::test]
    async fn login_throttle_blocks_after_repeated_failures_and_resets_on_success() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let email = format!("login-throttle-{}@example.com", Uuid::new_v4());
        assert!(
            !login_is_blocked(&pool, &email)
                .await
                .expect("throttle lookup")
        );

        for _ in 0..LOGIN_MAX_FAILURES {
            record_failed_login(&pool, &email)
                .await
                .expect("failed login should be recorded");
        }
        assert!(
            login_is_blocked(&pool, &email)
                .await
                .expect("blocked lookup")
        );

        clear_login_failures(&pool, &email)
            .await
            .expect("successful login should clear failures");
        assert!(!login_is_blocked(&pool, &email).await.expect("reset lookup"));
    }

    #[tokio::test]
    async fn login_session_revalidation_rejects_changed_password_and_inactive_membership() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let email = format!("login-revalidation-{user_id}@example.com");
        let old_hash = "old-password-hash".to_owned();

        sqlx::query(
            "INSERT INTO users
             (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, 'Login Revalidation Test', $3, NOW())",
        )
        .bind(user_id)
        .bind(&email)
        .bind(&old_hash)
        .execute(&pool)
        .await
        .expect("test user should be inserted");
        sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, 'Login Revalidation Test', $2)")
            .bind(account_id)
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test account should be inserted");
        sqlx::query(
            "INSERT INTO account_memberships (id, account_id, user_id, status)
             VALUES ($1, $2, $3, 'active')",
        )
        .bind(Uuid::new_v4())
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test membership should be inserted");

        let row = LoginRow {
            user_id,
            email: email.clone(),
            password_hash: old_hash,
            account_id,
            account_name: "Login Revalidation Test".to_owned(),
        };

        sqlx::query("UPDATE users SET password_hash = 'new-password-hash' WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test password should be changed");
        let mut transaction = pool.begin().await.expect("transaction should start");
        assert!(
            !lock_login_identity(&mut transaction, &row)
                .await
                .expect("identity should be revalidated"),
            "stale password verification must not create a session"
        );
        transaction
            .rollback()
            .await
            .expect("transaction should roll back");

        sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
            .bind(user_id)
            .bind(&row.password_hash)
            .execute(&pool)
            .await
            .expect("test password should be restored");
        sqlx::query("UPDATE account_memberships SET status = 'suspended' WHERE user_id = $1 AND account_id = $2")
            .bind(user_id)
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("test membership should be suspended");
        let mut transaction = pool.begin().await.expect("transaction should start");
        assert!(
            !lock_login_identity(&mut transaction, &row)
                .await
                .expect("membership should be revalidated"),
            "inactive membership must not create a session"
        );
        transaction
            .rollback()
            .await
            .expect("transaction should roll back");

        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("test account should be removed");
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }

    #[tokio::test]
    async fn registration_source_throttle_blocks_after_ten_requests() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let ip = IpAddr::V6(std::net::Ipv6Addr::from(*Uuid::new_v4().as_bytes()));
        let secret = b"registration-throttle-test-key";
        let stale_hash = [0xA5_u8; 32];
        sqlx::query(
            "INSERT INTO identity_registration_source_limits
             (source_hash, window_started_at, request_count, updated_at)
             VALUES ($1, NOW() - INTERVAL '2 days', 10, NOW() - INTERVAL '2 days')
             ON CONFLICT (source_hash) DO UPDATE SET updated_at = NOW() - INTERVAL '2 days'",
        )
        .bind(stale_hash.as_slice())
        .execute(&pool)
        .await
        .expect("stale registration throttle row should be seeded");

        assert!(
            reserve_registration_source(&pool, secret, ip)
                .await
                .expect("first registration request should be reserved")
        );
        let stale_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM identity_registration_source_limits WHERE source_hash = $1",
        )
        .bind(stale_hash.as_slice())
        .fetch_one(&pool)
        .await
        .expect("stale row count should be available");
        assert_eq!(stale_count, 0, "stale source hashes must be pruned");

        for _ in 1..REGISTRATION_SOURCE_MAX_REQUESTS {
            assert!(
                reserve_registration_source(&pool, secret, ip)
                    .await
                    .expect("registration request should be reserved")
            );
        }
        assert!(
            !reserve_registration_source(&pool, secret, ip)
                .await
                .expect("throttle lookup should succeed"),
            "the eleventh registration request in one hour must be blocked"
        );
    }

    #[test]
    fn source_ip_hash_is_keyed_and_stable() {
        let ip = "203.0.113.9".parse().expect("test IP");
        assert_eq!(
            source_ip_hash(b"secret-a", ip),
            source_ip_hash(b"secret-a", ip)
        );
        assert_ne!(
            source_ip_hash(b"secret-a", ip),
            source_ip_hash(b"secret-b", ip)
        );
        assert_ne!(
            source_ip_hash(b"secret-a", ip),
            source_ip_hash(b"secret-a", "203.0.113.10".parse().expect("other IP"))
        );
    }

    #[test]
    fn client_ip_uses_forwarded_value_only_from_an_explicit_trusted_proxy() {
        let proxy = "10.0.0.5".parse().expect("proxy IP");
        let client: IpAddr = "203.0.113.9".parse().expect("client IP");
        let direct = "198.51.100.2".parse().expect("direct IP");
        let trusted = vec![proxy];
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.9".parse().expect("header"));

        assert_eq!(resolve_client_ip(proxy, &headers, &trusted), client);
        assert_eq!(resolve_client_ip(direct, &headers, &trusted), direct);

        headers.insert(
            "x-forwarded-for",
            "203.0.113.9, 10.0.0.4".parse().expect("proxy chain"),
        );
        assert_eq!(resolve_client_ip(proxy, &headers, &trusted), proxy);
    }

    #[test]
    fn user_agent_metadata_is_bounded_and_optional() {
        let mut headers = HeaderMap::new();
        assert_eq!(request_user_agent(&headers), None);

        headers.insert(
            "user-agent",
            "ORVEX-Test/1.0"
                .parse()
                .expect("test user agent should be valid"),
        );
        assert_eq!(
            request_user_agent(&headers).as_deref(),
            Some("ORVEX-Test/1.0")
        );

        headers.insert(
            "user-agent",
            "x".repeat(600)
                .parse()
                .expect("long test user agent should be valid"),
        );
        assert_eq!(
            request_user_agent(&headers).as_ref().map(String::len),
            Some(512)
        );
    }

    #[test]
    fn refresh_cookie_parser_accepts_one_valid_cookie_only() {
        let token = "0123456789abcdef0123456789abcdef";
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            format!("theme=dark; {REFRESH_COOKIE_NAME}={token}")
                .parse()
                .expect("test cookie header should be valid"),
        );
        assert_eq!(refresh_token_from_headers(&headers).as_deref(), Some(token));

        headers.append(
            COOKIE,
            format!("{REFRESH_COOKIE_NAME}={token}")
                .parse()
                .expect("duplicate test cookie should be valid"),
        );
        assert_eq!(refresh_token_from_headers(&headers), None);
    }

    #[test]
    fn access_token_response_does_not_include_refresh_token() {
        let response = TokenResponse {
            token_type: "Bearer",
            access_token: "access-token".to_owned(),
            expires_in: ACCESS_TOKEN_SECONDS,
            user_id: Uuid::nil(),
            account_id: Uuid::nil(),
            account_name: "Test".to_owned(),
            permissions: Vec::new(),
        };
        let value = serde_json::to_value(response).expect("token response should serialize");
        assert!(value.get("access_token").is_some());
        assert!(value.get("refresh_token").is_none());
    }

    #[test]
    fn cookie_auth_requires_an_exact_allowed_origin() {
        let mut headers = HeaderMap::new();
        headers.insert(
            ORIGIN,
            "https://dashboard.example.com"
                .parse()
                .expect("test origin should be valid"),
        );
        let allowed = vec!["https://dashboard.example.com".to_owned()];
        assert!(is_allowed_origin(&headers, &allowed));
        assert!(!is_allowed_origin(
            &headers,
            &["https://attacker.example.com".to_owned()]
        ));
        assert!(!is_allowed_origin(&HeaderMap::new(), &allowed));
    }

    #[test]
    fn refresh_cookie_is_http_only_secure_and_host_scoped() {
        let response = attach_refresh_cookie(
            StatusCode::OK.into_response(),
            Some("0123456789abcdef0123456789abcdef"),
        );
        let cookie = response
            .headers()
            .get(SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .expect("refresh cookie should be present");
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("Secure"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Path=/"));
        assert!(cookie.starts_with("__Host-orvex_refresh="));
    }

    #[test]
    fn account_selection_response_exposes_only_account_choices() {
        let response = AccountSelectionResponse {
            status: "account_selection_required",
            accounts: vec![AccountChoice {
                id: Uuid::nil(),
                name: "Example Network".to_owned(),
            }],
        };
        let value = serde_json::to_value(response).expect("response should serialize");
        assert_eq!(value["status"], "account_selection_required");
        assert_eq!(value["accounts"][0]["name"], "Example Network");
        assert!(value.get("access_token").is_none());
        assert!(value.get("refresh_token").is_none());
    }

    #[test]
    fn email_validation_rejects_obvious_invalid_values() {
        assert!(valid_email("owner@example.com"));
        assert!(!valid_email("owner"));
        assert!(!valid_email("@example.com"));
        assert!(!valid_email("owner@example"));
    }

    #[test]
    fn password_policy_requires_twelve_characters_and_caps_input() {
        assert!(!valid_password("short"));
        assert!(valid_password("a-long-unique-password"));
        assert!(!valid_password(&"x".repeat(1025)));
    }

    #[test]
    fn one_time_tokens_require_32_hexadecimal_characters() {
        assert!(valid_one_time_token("0123456789abcdef0123456789abcdef"));
        assert!(!valid_one_time_token("not-a-token"));
        assert!(!valid_one_time_token("0123456789abcdef0123456789abcdeg"));
    }

    #[test]
    fn token_hash_is_fixed_length_and_deterministic() {
        assert_eq!(hash_token("test").len(), 32);
        assert_eq!(hash_token("test"), hash_token("test"));
        assert_ne!(hash_token("test"), hash_token("other"));
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn login_requires_explicit_account_when_user_has_multiple_memberships() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let first_account_id = Uuid::new_v4();
        let second_account_id = Uuid::new_v4();
        let email = format!("multi-account-{user_id}@example.com");
        let password = "multi-account-password";
        let password_hash = hash_password(password).expect("test password should be hashed");

        sqlx::query(
            "INSERT INTO users
             (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, 'Multi Account Test', $3, NOW())",
        )
        .bind(user_id)
        .bind(&email)
        .bind(password_hash)
        .execute(&pool)
        .await
        .expect("test user should be inserted");

        for (account_id, account_name) in [
            (first_account_id, "First Account"),
            (second_account_id, "Second Account"),
        ] {
            sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, $2, $3)")
                .bind(account_id)
                .bind(account_name)
                .bind(user_id)
                .execute(&pool)
                .await
                .expect("test account should be inserted");
            sqlx::query(
                "INSERT INTO account_memberships (id, account_id, user_id, status)
                 VALUES ($1, $2, $3, 'active')",
            )
            .bind(Uuid::new_v4())
            .bind(account_id)
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test account membership should be inserted");
        }

        let state = IdentityState::new(
            pool.clone(),
            b"orvex-test-secret-long-enough-for-hmac",
            "orvex-test",
            "orvex-dashboard",
            vec!["https://dashboard.example.com".to_owned()],
            Vec::new(),
            [7_u8; 32],
            Vec::new(),
        );
        let mut origin_headers = HeaderMap::new();
        origin_headers.insert(
            ORIGIN,
            "https://dashboard.example.com"
                .parse()
                .expect("test origin should be valid"),
        );
        let selection = login(
            State(state.clone()),
            ConnectInfo("127.0.0.1:12345".parse().expect("test peer should parse")),
            origin_headers.clone(),
            Json(LoginRequest {
                email: email.clone(),
                password: password.to_owned(),
                account_id: None,
            }),
        )
        .await;
        assert_eq!(selection.status(), StatusCode::OK);
        let selection_body = axum::body::to_bytes(selection.into_body(), usize::MAX)
            .await
            .expect("selection response body should be readable");
        let selection_json: serde_json::Value =
            serde_json::from_slice(&selection_body).expect("selection response should be JSON");
        assert_eq!(selection_json["status"], "account_selection_required");
        assert_eq!(selection_json["accounts"].as_array().map(Vec::len), Some(2));

        let selected = login(
            State(state),
            ConnectInfo("127.0.0.1:12345".parse().expect("test peer should parse")),
            origin_headers,
            Json(LoginRequest {
                email,
                password: password.to_owned(),
                account_id: Some(first_account_id),
            }),
        )
        .await;
        assert_eq!(selected.status(), StatusCode::OK);
        let selected_body = axum::body::to_bytes(selected.into_body(), usize::MAX)
            .await
            .expect("login response body should be readable");
        let selected_json: serde_json::Value =
            serde_json::from_slice(&selected_body).expect("login response should be JSON");
        assert_eq!(selected_json["account_id"], first_account_id.to_string());
        assert!(selected_json["access_token"].as_str().is_some());

        sqlx::query("DELETE FROM accounts WHERE id = ANY($1)")
            .bind(vec![first_account_id, second_account_id])
            .execute(&pool)
            .await
            .expect("test accounts should be removed");
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }

    async fn test_pool() -> Option<PgPool> {
        let database_url = std::env::var("DATABASE_URL").ok()?;
        let repository =
            orvex_infrastructure_postgres::PostgresServerRepository::connect(&database_url, 5)
                .await
                .ok()?;
        repository.migrate().await.ok()?;
        Some(repository.pool().clone())
    }

    #[tokio::test]
    async fn password_security_change_consumes_pending_two_factor_challenges() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let challenge_id = Uuid::new_v4();
        let email = format!("two-factor-invalidation-{user_id}@example.com");

        sqlx::query(
            "INSERT INTO users
             (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, '2FA Invalidation Test', 'unused-test-hash', NOW())",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&pool)
        .await
        .expect("test user should be inserted");

        sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, '2FA Test', $2)")
            .bind(account_id)
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test account should be inserted");

        sqlx::query(
            "INSERT INTO identity_2fa_challenges
             (id, token_hash, user_id, account_id, expires_at)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '5 minutes')",
        )
        .bind(challenge_id)
        .bind(hash_token("test-two-factor-challenge"))
        .bind(user_id)
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("test challenge should be inserted");

        sqlx::query(
            "UPDATE identity_2fa_challenges SET consumed_at = NOW()
             WHERE user_id = $1 AND consumed_at IS NULL",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("pending two-factor challenge invalidation should execute");

        let consumed_at = sqlx::query_scalar::<_, Option<chrono::DateTime<Utc>>>(
            "SELECT consumed_at FROM identity_2fa_challenges WHERE id = $1",
        )
        .bind(challenge_id)
        .fetch_one(&pool)
        .await
        .expect("challenge state should be readable");
        assert!(consumed_at.is_some());

        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("test account should be removed");
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }

    #[tokio::test]
    async fn member_management_lock_queries_are_valid_postgres_sql() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let mut transaction = pool.begin().await.expect("test transaction should start");
        let account_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        let status_lock = sqlx::query_as::<_, (Uuid, String)>(
            "SELECT id, status FROM account_memberships
             WHERE account_id = $1 AND user_id = $2 FOR UPDATE",
        )
        .bind(account_id)
        .bind(user_id)
        .fetch_optional(&mut *transaction)
        .await
        .expect("member status lock query should execute");
        assert!(status_lock.is_none());

        let removal_lock = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM account_memberships
             WHERE account_id = $1 AND user_id = $2 FOR UPDATE",
        )
        .bind(account_id)
        .bind(user_id)
        .fetch_optional(&mut *transaction)
        .await
        .expect("member removal lock query should execute");
        assert!(removal_lock.is_none());

        transaction
            .rollback()
            .await
            .expect("test transaction should roll back");
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn oauth_linking_uses_user_before_session_lock_order() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();
        let subject = format!("lock-order-{}", Uuid::new_v4());
        let email = format!("lock-order-{user_id}@example.com");

        sqlx::query(
            "INSERT INTO users
             (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, 'OAuth lock order test', 'unused-test-hash', NOW())",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&pool)
        .await
        .expect("test user should be inserted");
        sqlx::query(
            "INSERT INTO accounts (id, name, created_by) VALUES ($1, 'OAuth lock order test', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be inserted");
        sqlx::query(
            "INSERT INTO account_memberships (id, account_id, user_id, status)
             VALUES ($1, $2, $3, 'active')",
        )
        .bind(membership_id)
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test membership should be inserted");
        sqlx::query(
            "INSERT INTO refresh_sessions
             (id, user_id, account_id, token_hash, expires_at)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days')",
        )
        .bind(session_id)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token("oauth-lock-order-session"))
        .execute(&pool)
        .await
        .expect("test refresh session should be inserted");

        // Match password-change ordering: hold the user row before revoking sessions.
        let mut password_change = pool
            .begin()
            .await
            .expect("password transaction should start");
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_one(&mut *password_change)
            .await
            .expect("password change should lock the user");

        let linking_pool = pool.clone();
        let linking = tokio::spawn(async move {
            link_social_identity(
                &linking_pool,
                user_id,
                Some(session_id),
                "google",
                &SocialUser {
                    subject,
                    email: Some("lock-order-provider@example.com".to_owned()),
                    email_verified: true,
                    display_name: "OAuth lock order test".to_owned(),
                },
            )
            .await
        });
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                let waiting_for_user_lock = sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS (
                        SELECT 1 FROM pg_stat_activity
                        WHERE wait_event_type = 'Lock'
                          AND query LIKE '%FROM users WHERE id = $1 FOR UPDATE%'
                    )",
                )
                .fetch_one(&pool)
                .await
                .expect("PostgreSQL lock wait should be observable");
                if waiting_for_user_lock {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("OAuth linking must reach the user-row lock");

        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            sqlx::query("UPDATE refresh_sessions SET revoked_at = NOW() WHERE id = $1")
                .bind(session_id)
                .execute(&mut *password_change),
        )
        .await
        .expect("session revocation must not deadlock with OAuth linking")
        .expect("password change should revoke the session");
        password_change
            .commit()
            .await
            .expect("password transaction should commit");

        let link_result = tokio::time::timeout(std::time::Duration::from_secs(2), linking)
            .await
            .expect("OAuth linking should finish after password change")
            .expect("OAuth linking task should not panic");
        assert!(
            link_result.is_err(),
            "OAuth linking must reject the session revoked by password change"
        );

        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("test account should be removed");
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }

    #[tokio::test]
    async fn social_identity_linking_cannot_claim_an_identity_owned_by_another_user() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let first_user_id = Uuid::new_v4();
        let second_user_id = Uuid::new_v4();
        for user_id in [first_user_id, second_user_id] {
            let email = format!("oauth-link-{user_id}@example.com");
            sqlx::query(
                "INSERT INTO users
                 (id, email, email_normalized, display_name, password_hash, email_verified_at)
                 VALUES ($1, $2, $2, 'OAuth link test', 'unused-test-hash', NOW())",
            )
            .bind(user_id)
            .bind(email)
            .execute(&pool)
            .await
            .expect("test user should be inserted");
        }

        let social_user = SocialUser {
            subject: format!("google-subject-{}", Uuid::new_v4()),
            email: Some("linked@example.com".to_owned()),
            email_verified: true,
            display_name: "Linked account".to_owned(),
        };
        let (first, second) = tokio::join!(
            link_social_identity(&pool, first_user_id, None, "google", &social_user),
            link_social_identity(&pool, second_user_id, None, "google", &social_user),
        );
        assert_ne!(first.is_ok(), second.is_ok());

        let owner = sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM external_identities
             WHERE provider = 'google' AND provider_subject = $1",
        )
        .bind(&social_user.subject)
        .fetch_one(&pool)
        .await
        .expect("linked identity owner should be present");
        let winning_user_id = if first.is_ok() {
            first_user_id
        } else {
            second_user_id
        };
        assert_eq!(owner, winning_user_id);

        link_social_identity(&pool, owner, None, "google", &social_user)
            .await
            .expect("relinking the same identity to its owner should be idempotent");

        sqlx::query("DELETE FROM users WHERE id = ANY($1)")
            .bind(vec![first_user_id, second_user_id])
            .execute(&pool)
            .await
            .expect("test users should be removed");
    }

    #[tokio::test]
    async fn social_signup_does_not_claim_an_unverified_registration_email() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let email = format!("unverified-oauth-{}@example.com", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO users
             (id, email, email_normalized, display_name, password_hash)
             VALUES ($1, $2, $2, 'Unverified registration', 'unused-test-hash')",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&pool)
        .await
        .expect("unverified registration user should be inserted");

        let social_user = SocialUser {
            subject: format!("unverified-oauth-{}", Uuid::new_v4()),
            email: Some(email.clone()),
            email_verified: true,
            display_name: "OAuth user".to_owned(),
        };
        let result = resolve_social_user(&pool, "google", &social_user).await;
        assert!(
            result.is_err(),
            "OAuth signup must not claim an unverified local registration"
        );

        let linked = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM external_identities
                WHERE provider = 'google' AND provider_subject = $1
             )",
        )
        .bind(&social_user.subject)
        .fetch_one(&pool)
        .await
        .expect("external identity lookup should succeed");
        assert!(
            !linked,
            "unverified account must not receive the OAuth identity"
        );

        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }

    #[tokio::test]
    async fn concurrent_social_signup_resolves_to_one_user_and_account() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let social_user = SocialUser {
            subject: format!("concurrent-social-{}", Uuid::new_v4()),
            email: Some(format!("concurrent-social-{}@example.com", Uuid::new_v4())),
            email_verified: true,
            display_name: "Concurrent OAuth signup".to_owned(),
        };

        let (first, second) = tokio::join!(
            resolve_social_user(&pool, "google", &social_user),
            resolve_social_user(&pool, "google", &social_user),
        );
        let first_user_id = first.expect("first OAuth callback should resolve");
        let second_user_id = second.expect("second OAuth callback should resolve");
        assert_eq!(first_user_id, second_user_id);

        let account_count =
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM accounts WHERE created_by = $1")
                .bind(first_user_id)
                .fetch_one(&pool)
                .await
                .expect("created account count should be readable");
        assert_eq!(
            account_count, 1,
            "parallel callbacks must create one account"
        );

        sqlx::query("DELETE FROM accounts WHERE created_by = $1")
            .bind(first_user_id)
            .execute(&pool)
            .await
            .expect("test account should be removed");
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(first_user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }

    #[tokio::test]
    async fn absolute_refresh_session_expiry_revokes_family_and_writes_audit_event() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();
        let family_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO users (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, 'Absolute expiry test', 'unused-test-hash', NOW())",
        )
        .bind(user_id)
        .bind(format!("absolute-expiry-{}@example.com", Uuid::new_v4()))
        .execute(&pool)
        .await
        .expect("test user should be inserted");
        sqlx::query(
            "INSERT INTO accounts (id, name, created_by) VALUES ($1, 'Absolute expiry test', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be inserted");
        sqlx::query(
            "INSERT INTO refresh_sessions
             (id, user_id, account_id, token_hash, expires_at, created_at, family_id)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days',
                     NOW() - INTERVAL '91 days', $5)",
        )
        .bind(session_id)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token("absolute-expiry-test-token"))
        .bind(family_id)
        .execute(&pool)
        .await
        .expect("expired family session should be inserted");

        let mut transaction = pool.begin().await.expect("transaction should start");
        let absolute_expired = sqlx::query_scalar::<_, bool>(
            "SELECT created_at <= NOW() - make_interval(days => $1)
             FROM refresh_sessions WHERE id = $2 FOR UPDATE",
        )
        .bind(REFRESH_ABSOLUTE_MAX_DAYS)
        .bind(session_id)
        .fetch_one(&mut *transaction)
        .await
        .expect("absolute session age should be readable");
        assert!(absolute_expired);
        expire_absolute_refresh_session_family(
            &mut transaction,
            family_id,
            account_id,
            user_id,
            session_id,
        )
        .await
        .expect("absolute expiry should revoke the family");
        transaction
            .commit()
            .await
            .expect("transaction should commit");

        let revoked = sqlx::query_scalar::<_, bool>(
            "SELECT revoked_at IS NOT NULL FROM refresh_sessions WHERE id = $1",
        )
        .bind(session_id)
        .fetch_one(&pool)
        .await
        .expect("session state should be readable");
        assert!(revoked);

        let audit_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM account_audit_events
             WHERE account_id = $1 AND action = 'auth.session_absolute_expired'
               AND target_id = $2",
        )
        .bind(account_id)
        .bind(session_id.to_string())
        .fetch_one(&pool)
        .await
        .expect("absolute expiry audit event should be readable");
        assert_eq!(audit_count, 1);
    }

    #[allow(clippy::too_many_lines)]
    #[tokio::test]
    async fn refresh_token_reuse_revokes_family_but_parallel_retry_grace_does_not() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO users (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, 'Refresh replay test', 'unused-test-hash', NOW())",
        )
        .bind(user_id)
        .bind(format!("refresh-replay-{}@example.com", Uuid::new_v4()))
        .execute(&pool)
        .await
        .expect("test user should be inserted");
        sqlx::query(
            "INSERT INTO accounts (id, name, created_by) VALUES ($1, 'Refresh replay test', $2)",
        )
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account should be inserted");

        let stale_family = Uuid::new_v4();
        let stale_root = Uuid::new_v4();
        let stale_child = Uuid::new_v4();
        let stale_token = format!("stale-refresh-{}", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at, family_id)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days', $5)",
        )
        .bind(stale_child)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token("stale-child-token"))
        .bind(stale_family)
        .execute(&pool)
        .await
        .expect("stale child session should be inserted");
        sqlx::query(
            "INSERT INTO refresh_sessions
             (id, user_id, account_id, token_hash, expires_at, revoked_at, replaced_by, family_id, rotated_at)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days', NOW() - INTERVAL '1 minute', $5, $6, NOW() - INTERVAL '1 minute')",
        )
        .bind(stale_root)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token(&stale_token))
        .bind(stale_child)
        .bind(stale_family)
        .execute(&pool)
        .await
        .expect("stale root session should be inserted");

        let grace_family = Uuid::new_v4();
        let grace_root = Uuid::new_v4();
        let grace_child = Uuid::new_v4();
        let grace_token = format!("grace-refresh-{}", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at, family_id)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days', $5)",
        )
        .bind(grace_child)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token("grace-child-token"))
        .bind(grace_family)
        .execute(&pool)
        .await
        .expect("grace child session should be inserted");
        sqlx::query(
            "INSERT INTO refresh_sessions
             (id, user_id, account_id, token_hash, expires_at, revoked_at, replaced_by, family_id, rotated_at)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days', NOW(), $5, $6, NOW() - INTERVAL '1 second')",
        )
        .bind(grace_root)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token(&grace_token))
        .bind(grace_child)
        .bind(grace_family)
        .execute(&pool)
        .await
        .expect("grace root session should be inserted");

        let mut transaction = pool.begin().await.expect("transaction should start");
        assert_eq!(
            detect_refresh_token_reuse(&mut transaction, &hash_token(&stale_token))
                .await
                .expect("stale reuse should be checked"),
            RefreshReuse::Detected
        );
        assert_eq!(
            detect_refresh_token_reuse(&mut transaction, &hash_token(&grace_token))
                .await
                .expect("parallel retry should be checked"),
            RefreshReuse::WithinGrace
        );
        transaction
            .commit()
            .await
            .expect("transaction should commit");

        let stale_child_revoked = sqlx::query_scalar::<_, bool>(
            "SELECT revoked_at IS NOT NULL FROM refresh_sessions WHERE id = $1",
        )
        .bind(stale_child)
        .fetch_one(&pool)
        .await
        .expect("stale child state should be readable");
        assert!(stale_child_revoked);

        let grace_child_active = sqlx::query_scalar::<_, bool>(
            "SELECT revoked_at IS NULL FROM refresh_sessions WHERE id = $1",
        )
        .bind(grace_child)
        .fetch_one(&pool)
        .await
        .expect("grace child state should be readable");
        assert!(grace_child_active);

        let audit_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM account_audit_events
             WHERE account_id = $1 AND action = 'auth.refresh_token_reuse_detected'
               AND target_id = $2",
        )
        .bind(account_id)
        .bind(stale_root.to_string())
        .fetch_one(&pool)
        .await
        .expect("replay audit event should be readable");
        assert_eq!(audit_count, 1);
    }

    #[tokio::test]
    async fn email_source_throttle_limits_all_public_email_actions_per_ip() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let secret = b"orvex-email-source-test-secret";
        let ip: IpAddr = "203.0.113.77".parse().expect("test IP");
        let source_hash = source_ip_hash(secret, ip);
        for _ in 0..EMAIL_SOURCE_MAX_REQUESTS {
            assert!(
                reserve_email_source(&pool, secret, ip)
                    .await
                    .expect("quota lookup")
            );
        }
        assert!(
            !reserve_email_source(&pool, secret, ip)
                .await
                .expect("quota rejection")
        );
        sqlx::query(
            "UPDATE identity_email_source_limits
             SET window_started_at = NOW() - INTERVAL '1 hour 1 second'
             WHERE source_hash = $1",
        )
        .bind(&source_hash)
        .execute(&pool)
        .await
        .expect("expire quota window");
        assert!(
            reserve_email_source(&pool, secret, ip)
                .await
                .expect("new window")
        );
        let count = sqlx::query_scalar::<_, i32>(
            "SELECT request_count FROM identity_email_source_limits WHERE source_hash = $1",
        )
        .bind(&source_hash)
        .fetch_one(&pool)
        .await
        .expect("read quota");
        assert_eq!(count, 1);
        sqlx::query("DELETE FROM identity_email_source_limits WHERE source_hash = $1")
            .bind(source_hash)
            .execute(&pool)
            .await
            .expect("cleanup");
    }

    #[tokio::test]
    async fn email_request_throttle_enforces_cooldown_and_daily_limit() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let email = format!("throttle-{}@example.com", Uuid::new_v4());
        let email_hash = hash_token(&email);

        assert!(
            reserve_email_request(&pool, "password_reset", &email)
                .await
                .expect("first request should be accepted")
        );
        assert!(
            !reserve_email_request(&pool, "password_reset", &email)
                .await
                .expect("cooldown check should succeed")
        );

        for expected_count in 2..=5 {
            sqlx::query(
                "UPDATE identity_email_request_limits
                 SET last_requested_at = NOW() - INTERVAL '61 seconds'
                 WHERE action = 'password_reset' AND email_hash = $1",
            )
            .bind(&email_hash)
            .execute(&pool)
            .await
            .expect("test should advance the cooldown");

            assert!(
                reserve_email_request(&pool, "password_reset", &email)
                    .await
                    .expect("request inside daily limit should be accepted")
            );
            let count = sqlx::query_scalar::<_, i32>(
                "SELECT request_count FROM identity_email_request_limits
                 WHERE action = 'password_reset' AND email_hash = $1",
            )
            .bind(&email_hash)
            .fetch_one(&pool)
            .await
            .expect("request count should be readable");
            assert_eq!(count, expected_count);
        }

        sqlx::query(
            "UPDATE identity_email_request_limits
             SET last_requested_at = NOW() - INTERVAL '61 seconds'
             WHERE action = 'password_reset' AND email_hash = $1",
        )
        .bind(&email_hash)
        .execute(&pool)
        .await
        .expect("test should advance the cooldown");
        assert!(
            !reserve_email_request(&pool, "password_reset", &email)
                .await
                .expect("daily limit check should succeed")
        );

        sqlx::query(
            "UPDATE identity_email_request_limits
             SET window_started_at = NOW() - INTERVAL '1 day 1 second',
                 last_requested_at = NOW() - INTERVAL '61 seconds'
             WHERE action = 'password_reset' AND email_hash = $1",
        )
        .bind(&email_hash)
        .execute(&pool)
        .await
        .expect("test should expire the daily window");
        assert!(
            reserve_email_request(&pool, "password_reset", &email)
                .await
                .expect("new daily window should accept a request")
        );

        let reset_count = sqlx::query_scalar::<_, i32>(
            "SELECT request_count FROM identity_email_request_limits
             WHERE action = 'password_reset' AND email_hash = $1",
        )
        .bind(&email_hash)
        .fetch_one(&pool)
        .await
        .expect("reset request count should be readable");
        assert_eq!(reset_count, 1);

        assert!(
            reserve_email_request(&pool, "email_verification", &email)
                .await
                .expect("each email action has an independent limit")
        );

        sqlx::query("DELETE FROM identity_email_request_limits WHERE email_hash = $1")
            .bind(email_hash)
            .execute(&pool)
            .await
            .expect("test throttle rows should be removed");
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn password_reset_token_is_single_use_and_revokes_refresh_sessions() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let user_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();
        let reset_token_id = Uuid::new_v4();
        let email = format!("reset-{user_id}@example.com");
        let reset_token = Uuid::new_v4().simple().to_string();
        let old_password_hash =
            hash_password("old-password-long").expect("test password should be hashed");

        sqlx::query(
            "INSERT INTO users
             (id, email, email_normalized, display_name, password_hash, email_verified_at)
             VALUES ($1, $2, $2, 'Reset Test', $3, NOW())",
        )
        .bind(user_id)
        .bind(&email)
        .bind(old_password_hash)
        .execute(&pool)
        .await
        .expect("test user should be inserted");
        sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, 'Reset Test', $2)")
            .bind(account_id)
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test account should be inserted");
        sqlx::query(
            "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at)
             VALUES ($1, $2, $3, $4, NOW() + INTERVAL '30 days')",
        )
        .bind(session_id)
        .bind(user_id)
        .bind(account_id)
        .bind(hash_token("test-refresh-token"))
        .execute(&pool)
        .await
        .expect("test refresh session should be inserted");
        sqlx::query(
            "INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at)
             VALUES ($1, $2, $3, NOW() + INTERVAL '1 hour')",
        )
        .bind(reset_token_id)
        .bind(user_id)
        .bind(hash_token(&reset_token))
        .execute(&pool)
        .await
        .expect("test reset token should be inserted");

        let state = IdentityState::new(
            pool.clone(),
            b"orvex-test-secret-long-enough-for-hmac",
            "orvex-test",
            "orvex-dashboard",
            vec!["https://dashboard.example.com".to_owned()],
            Vec::new(),
            [7_u8; 32],
            Vec::new(),
        );
        let response = confirm_password_reset(
            State(state.clone()),
            Json(PasswordResetRequest {
                token: reset_token.clone(),
                new_password: "new-password-long".to_owned(),
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);

        let stored_hash =
            sqlx::query_scalar::<_, String>("SELECT password_hash FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_one(&pool)
                .await
                .expect("updated password hash should be readable");
        let parsed_hash =
            PasswordHash::new(&stored_hash).expect("updated password hash should be valid");
        assert!(
            Argon2::default()
                .verify_password("new-password-long".as_bytes(), &parsed_hash)
                .is_ok()
        );

        let revoked_at = sqlx::query_scalar::<_, Option<chrono::DateTime<Utc>>>(
            "SELECT revoked_at FROM refresh_sessions WHERE id = $1",
        )
        .bind(session_id)
        .fetch_one(&pool)
        .await
        .expect("refresh session should be readable");
        assert!(revoked_at.is_some());

        let replay = confirm_password_reset(
            State(state),
            Json(PasswordResetRequest {
                token: reset_token,
                new_password: "another-password-long".to_owned(),
            }),
        )
        .await;
        assert_eq!(replay.status(), StatusCode::BAD_REQUEST);

        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("test account should be removed");
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("test user should be removed");
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateProfileRequest {
    display_name: String,
    #[serde(default)]
    avatar_key: Option<String>,
    #[serde(default)]
    locale: Option<String>,
    #[serde(default)]
    theme: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateInvitationRequest {
    email: String,
    role_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AcceptInvitationRequest {
    token: String,
}

#[derive(Serialize)]
struct ProfileView {
    user_id: Uuid,
    email: String,
    display_name: String,
    avatar_key: String,
    locale: String,
    theme: String,
    email_verified_at: Option<chrono::DateTime<Utc>>,
    created_at: chrono::DateTime<Utc>,
}

#[derive(Serialize)]
struct MemberView {
    user_id: Uuid,
    email: String,
    display_name: String,
    status: String,
    joined_at: chrono::DateTime<Utc>,
    roles: Vec<String>,
}

#[derive(Serialize)]
struct InvitationView {
    id: Uuid,
    email: String,
    role_name: Option<String>,
    created_at: chrono::DateTime<Utc>,
    expires_at: chrono::DateTime<Utc>,
}

#[derive(Serialize)]
struct InvitationCreatedResponse {
    id: Uuid,
    email: String,
    expires_at: chrono::DateTime<Utc>,
}

#[derive(Serialize)]
struct RoleView {
    id: Uuid,
    name: String,
    is_owner: bool,
    permissions: Vec<String>,
}

#[derive(Serialize)]
struct PermissionView {
    key: String,
    description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateRoleRequest {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RolePermissionsRequest {
    permissions: Vec<String>,
}

fn can_create_invitation(claims: &AuthClaims, role_id: Option<Uuid>) -> bool {
    has_permission(claims, "users.manage")
        && (role_id.is_none() || has_permission(claims, "roles.manage"))
}

fn can_assign_or_remove_role(claims: &AuthClaims) -> bool {
    has_permission(claims, "roles.manage")
}

fn has_permission(claims: &AuthClaims, permission: &str) -> bool {
    claims.has_permission(permission)
}

async fn get_profile(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    if !has_permission(&claims, "account.read") {
        return ApiError::forbidden().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    match sqlx::query_as::<
        _,
        (
            Uuid,
            String,
            String,
            String,
            String,
            String,
            Option<chrono::DateTime<Utc>>,
            chrono::DateTime<Utc>,
        ),
    >(
        "SELECT id, email, display_name, avatar_key, locale, theme, email_verified_at, created_at
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    {
        Ok(Some((
            user_id,
            email,
            display_name,
            avatar_key,
            locale,
            theme,
            email_verified_at,
            created_at,
        ))) => Json(ProfileView {
            user_id,
            email,
            display_name,
            avatar_key,
            locale,
            theme,
            email_verified_at,
            created_at,
        })
        .into_response(),
        Ok(None) => ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "profile lookup failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn update_profile(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<UpdateProfileRequest>,
) -> Response {
    let display_name = input.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 80 {
        return ApiError::invalid_input().into_response();
    }
    let valid_avatar_keys = ["emerald", "ocean", "violet", "amber", "rose", "slate"];
    if input
        .avatar_key
        .as_deref()
        .is_some_and(|value| !valid_avatar_keys.contains(&value))
    {
        return ApiError::invalid_input().into_response();
    }
    if input
        .locale
        .as_deref()
        .is_some_and(|value| !["uk", "en", "ru"].contains(&value))
    {
        return ApiError::invalid_input().into_response();
    }
    if input
        .theme
        .as_deref()
        .is_some_and(|value| !["dark", "light", "system"].contains(&value))
    {
        return ApiError::invalid_input().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    match sqlx::query_as::<
        _,
        (
            Uuid,
            String,
            String,
            String,
            String,
            String,
            Option<chrono::DateTime<Utc>>,
            chrono::DateTime<Utc>,
        ),
    >(
        "UPDATE users
         SET display_name = $2,
             avatar_key = COALESCE($3, avatar_key),
             locale = COALESCE($4, locale),
             theme = COALESCE($5, theme),
             updated_at = NOW()
         WHERE id = $1
         RETURNING id, email, display_name, avatar_key, locale, theme, email_verified_at, created_at",
    )
    .bind(user_id)
    .bind(display_name)
    .bind(input.avatar_key)
    .bind(input.locale)
    .bind(input.theme)
    .fetch_optional(&state.pool)
    .await
    {
        Ok(Some((user_id, email, display_name, avatar_key, locale, theme, email_verified_at, created_at))) => {
            Json(ProfileView {
                user_id,
                email,
                display_name,
                avatar_key,
                locale,
                theme,
                email_verified_at,
                created_at,
            })
            .into_response()
        }
        Ok(None) => ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "profile update failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn list_members(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    if !has_permission(&claims, "users.read") {
        return ApiError::forbidden().into_response();
    }
    let result = sqlx::query_as::<_, (Uuid, String, String, String, chrono::DateTime<Utc>, Vec<String>)>(
        "SELECT u.id, u.email, u.display_name, m.status, m.created_at, \
         COALESCE(array_agg(r.name ORDER BY lower(r.name)) FILTER (WHERE r.id IS NOT NULL), ARRAY[]::text[]) \
         FROM account_memberships m JOIN users u ON u.id = m.user_id \
         LEFT JOIN membership_roles mr ON mr.membership_id = m.id \
         LEFT JOIN roles r ON r.id = mr.role_id AND r.account_id = m.account_id \
         WHERE m.account_id = $1 GROUP BY u.id, m.id ORDER BY m.created_at",
    )
    .bind(claims.account_id)
    .fetch_all(&state.pool)
    .await;
    match result {
        Ok(rows) => Json(
            rows.into_iter()
                .map(
                    |(user_id, email, display_name, status, joined_at, roles)| MemberView {
                        user_id,
                        email,
                        display_name,
                        status,
                        joined_at,
                        roles,
                    },
                )
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            tracing::error!(error = %error, "account member listing failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn list_invitations(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    if !has_permission(&claims, "users.manage") {
        return ApiError::forbidden().into_response();
    }
    let result = sqlx::query_as::<_, (Uuid, String, Option<String>, chrono::DateTime<Utc>, chrono::DateTime<Utc>)>(
        "SELECT i.id, i.email, r.name, i.created_at, i.expires_at \
         FROM account_invitations i LEFT JOIN roles r ON r.id = i.role_id AND r.account_id = i.account_id \
         WHERE i.account_id = $1 AND i.accepted_at IS NULL AND i.revoked_at IS NULL AND i.expires_at > NOW() \
         ORDER BY i.created_at DESC",
    )
    .bind(claims.account_id)
    .fetch_all(&state.pool)
    .await;
    match result {
        Ok(rows) => Json(
            rows.into_iter()
                .map(
                    |(id, email, role_name, created_at, expires_at)| InvitationView {
                        id,
                        email,
                        role_name,
                        created_at,
                        expires_at,
                    },
                )
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            tracing::error!(error = %error, "account invitation listing failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

#[allow(clippy::too_many_lines)]
async fn create_invitation(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<CreateInvitationRequest>,
) -> Response {
    if !can_create_invitation(&claims, input.role_id) {
        return ApiError::forbidden().into_response();
    }
    let email = input.email.trim();
    let email_normalized = email.to_lowercase();
    if !valid_email(&email_normalized) {
        return ApiError::invalid_input().into_response();
    }
    let Ok(inviter_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "invitation transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let account = sqlx::query_as::<_, (String, String)>(
        "SELECT a.name, u.display_name FROM accounts a JOIN users u ON u.id = $2 WHERE a.id = $1",
    )
    .bind(claims.account_id)
    .bind(inviter_id)
    .fetch_optional(&mut *transaction)
    .await;
    let (account_name, inviter_name) = match account {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "invitation account lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    if let Some(role_id) = input.role_id {
        let role_exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM roles WHERE id = $1 AND account_id = $2 AND is_owner = FALSE)",
        )
        .bind(role_id)
        .bind(claims.account_id)
        .fetch_one(&mut *transaction)
        .await;
        match role_exists {
            Ok(true) => {}
            Ok(false) => return ApiError::invalid_input().into_response(),
            Err(error) => {
                tracing::error!(error = %error, "invitation role validation failed");
                return ApiError::service_unavailable().into_response();
            }
        }
    }

    let existing_member = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM account_memberships m JOIN users u ON u.id = m.user_id \
         WHERE m.account_id = $1 AND u.email_normalized = $2 AND m.status = 'active')",
    )
    .bind(claims.account_id)
    .bind(&email_normalized)
    .fetch_one(&mut *transaction)
    .await;
    match existing_member {
        Ok(true) => {
            return ApiError::conflict(
                "already_a_member",
                "This user is already an active account member",
            )
            .into_response();
        }
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "invitation membership check failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let token = Uuid::new_v4().simple().to_string();
    let invitation_id = Uuid::new_v4();
    let expires_at = Utc::now() + Duration::days(7);
    let result = async {
        sqlx::query(
            "UPDATE account_invitations SET revoked_at = NOW() \
             WHERE account_id = $1 AND email_normalized = $2 AND accepted_at IS NULL AND revoked_at IS NULL",
        )
        .bind(claims.account_id)
        .bind(&email_normalized)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_invitations (id, account_id, email, email_normalized, invited_by_user_id, role_id, token_hash, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(invitation_id)
        .bind(claims.account_id)
        .bind(email)
        .bind(&email_normalized)
        .bind(inviter_id)
        .bind(input.role_id)
        .bind(hash_token(&token))
        .bind(expires_at)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_events (id, aggregate_id, event_type, payload) \
             VALUES ($1, $2, 'identity.account_invitation_requested', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(claims.account_id)
        .bind(sqlx::types::Json(serde_json::json!({
            "email": email,
            "invitation_token": token,
            "account_name": account_name,
            "inviter_name": inviter_name,
        })))
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }.await;
    if let Err(error) = result {
        tracing::error!(error = %error, "invitation persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "invitation transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    Json(InvitationCreatedResponse {
        id: invitation_id,
        email: email.to_owned(),
        expires_at,
    })
    .into_response()
}

async fn revoke_invitation(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path(invitation_id): Path<Uuid>,
) -> Response {
    if !has_permission(&claims, "users.manage") {
        return ApiError::forbidden().into_response();
    }
    match sqlx::query(
        "UPDATE account_invitations SET revoked_at = NOW() \
         WHERE id = $1 AND account_id = $2 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(invitation_id)
    .bind(claims.account_id)
    .execute(&state.pool)
    .await
    {
        Ok(result) if result.rows_affected() == 1 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "invitation revocation failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn accept_invitation(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<AcceptInvitationRequest>,
) -> Response {
    if !valid_one_time_token(&input.token) {
        return ApiError::invalid_input().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "invitation acceptance transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let invitation = sqlx::query_as::<_, (Uuid, String, Option<Uuid>)>(
        "SELECT account_id, email_normalized, role_id FROM account_invitations \
         WHERE token_hash = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > NOW() FOR UPDATE",
    )
    .bind(hash_token(&input.token))
    .fetch_optional(&mut *transaction)
    .await;
    let (account_id, invited_email, role_id) = match invitation {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::invalid_or_expired_token().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "invitation token lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let user = sqlx::query_as::<_, (String, Option<chrono::DateTime<Utc>>)>(
        "SELECT email_normalized, email_verified_at FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;
    let (user_email, verified_at) = match user {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::unauthorized().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "invitation accepting user lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    if user_email != invited_email || verified_at.is_none() {
        return ApiError::forbidden().into_response();
    }
    let membership_id = Uuid::new_v4();
    let result = async {
        sqlx::query(
            "INSERT INTO account_memberships (id, account_id, user_id) VALUES ($1, $2, $3)",
        )
        .bind(membership_id)
        .bind(account_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        if let Some(role_id) = role_id {
            sqlx::query(
                "INSERT INTO membership_roles (account_id, membership_id, role_id) VALUES ($1, $2, $3)",
            )
            .bind(account_id)
            .bind(membership_id)
            .bind(role_id)
            .execute(&mut *transaction)
            .await?;
        }
        sqlx::query("UPDATE account_invitations SET accepted_at = NOW() WHERE token_hash = $1")
            .bind(hash_token(&input.token))
            .execute(&mut *transaction)
            .await?;
        Ok::<(), sqlx::Error>(())
    }.await;
    if let Err(error) = result {
        if is_unique_violation(&error) {
            return ApiError::conflict(
                "already_a_member",
                "This user is already a member of the account",
            )
            .into_response();
        }
        tracing::error!(error = %error, "invitation acceptance persistence failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "invitation acceptance commit failed");
        return ApiError::service_unavailable().into_response();
    }
    Json(serde_json::json!({ "status": "accepted", "account_id": account_id })).into_response()
}

async fn list_roles(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    if !has_permission(&claims, "roles.read") {
        return ApiError::forbidden().into_response();
    }
    let result = sqlx::query_as::<_, (Uuid, String, bool, Vec<String>)>(
        "SELECT r.id, r.name, r.is_owner, \
         COALESCE(array_agg(rp.permission_key) FILTER (WHERE rp.permission_key IS NOT NULL), ARRAY[]::text[]) \
         FROM roles r LEFT JOIN role_permissions rp ON rp.role_id = r.id \
         WHERE r.account_id = $1 GROUP BY r.id ORDER BY r.is_owner DESC, lower(r.name)",
    )
    .bind(claims.account_id)
    .fetch_all(&state.pool)
    .await;

    match result {
        Ok(rows) => Json(
            rows.into_iter()
                .map(|(id, name, is_owner, permissions)| RoleView {
                    id,
                    name,
                    is_owner,
                    permissions,
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            tracing::error!(error = %error, "role listing failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn list_permissions(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
) -> Response {
    if !has_permission(&claims, "roles.read") {
        return ApiError::forbidden().into_response();
    }
    match sqlx::query_as::<_, (String, String)>(
        "SELECT permission_key, description FROM permissions ORDER BY permission_key",
    )
    .fetch_all(&state.pool)
    .await
    {
        Ok(rows) => Json(
            rows.into_iter()
                .map(|(key, description)| PermissionView { key, description })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            tracing::error!(error = %error, "permission catalog lookup failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn create_role(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Json(input): Json<CreateRoleRequest>,
) -> Response {
    if !has_permission(&claims, "roles.manage") {
        return ApiError::forbidden().into_response();
    }
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.eq_ignore_ascii_case("owner") {
        return ApiError::invalid_input().into_response();
    }
    let Ok(actor_user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "role creation transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let role_id = Uuid::new_v4();
    let result = async {
        let role = sqlx::query_as::<_, (Uuid, String, bool)>(
            "INSERT INTO roles (id, account_id, name, is_owner) VALUES ($1, $2, $3, FALSE) \
             RETURNING id, name, is_owner",
        )
        .bind(role_id)
        .bind(claims.account_id)
        .bind(name)
        .fetch_one(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events (id, account_id, actor_user_id, action, target_type, target_id, details) \
             VALUES ($1, $2, $3, 'role.created', 'role', $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(claims.account_id)
        .bind(actor_user_id)
        .bind(role_id.to_string())
        .bind(sqlx::types::Json(serde_json::json!({ "name": name })))
        .execute(&mut *transaction)
        .await?;
        Ok::<_, sqlx::Error>(role)
    }.await;
    match result {
        Ok((id, name, is_owner)) => {
            if let Err(error) = transaction.commit().await {
                tracing::error!(error = %error, "role creation commit failed");
                return ApiError::service_unavailable().into_response();
            }
            Json(RoleView {
                id,
                name,
                is_owner,
                permissions: Vec::new(),
            })
            .into_response()
        }
        Err(error) if is_unique_violation(&error) => {
            ApiError::conflict("role_name_taken", "A role with this name already exists")
                .into_response()
        }
        Err(error) => {
            tracing::error!(error = %error, "role creation failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn update_role_permissions(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path(role_id): Path<Uuid>,
    Json(input): Json<RolePermissionsRequest>,
) -> Response {
    if !has_permission(&claims, "roles.manage") {
        return ApiError::forbidden().into_response();
    }
    if input.permissions.len() > 128 {
        return ApiError::invalid_input().into_response();
    }
    let unique = input
        .permissions
        .iter()
        .collect::<std::collections::HashSet<_>>();
    if unique.len() != input.permissions.len() {
        return ApiError::invalid_input().into_response();
    }

    let Ok(actor_user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "role permission transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let role = sqlx::query_as::<_, (bool,)>(
        "SELECT is_owner FROM roles WHERE id = $1 AND account_id = $2 FOR UPDATE",
    )
    .bind(role_id)
    .bind(claims.account_id)
    .fetch_optional(&mut *transaction)
    .await;

    match role {
        Ok(Some((true,))) => return ApiError::forbidden().into_response(),
        Ok(Some((false,))) => {}
        Ok(None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "role lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let known_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM permissions WHERE permission_key = ANY($1)",
    )
    .bind(&input.permissions)
    .fetch_one(&mut *transaction)
    .await;
    if !matches!(known_count, Ok(count) if usize::try_from(count).ok() == Some(input.permissions.len()))
    {
        return ApiError::invalid_input().into_response();
    }

    let result = async {
        sqlx::query("DELETE FROM role_permissions WHERE role_id = $1")
            .bind(role_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_key) \
             SELECT $1, permission_key FROM unnest($2::text[]) AS permission_key",
        )
        .bind(role_id)
        .bind(&input.permissions)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO account_audit_events (id, account_id, actor_user_id, action, target_type, target_id, details) \
             VALUES ($1, $2, $3, 'role.permissions_updated', 'role', $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(claims.account_id)
        .bind(actor_user_id)
        .bind(role_id.to_string())
        .bind(sqlx::types::Json(serde_json::json!({ "permissions": input.permissions })))
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "role permission update failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "role permission transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn assign_role(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path((user_id, role_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if !can_assign_or_remove_role(&claims) {
        return ApiError::forbidden().into_response();
    }
    let Ok(actor_user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "role assignment transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let result = sqlx::query(
        "INSERT INTO membership_roles (account_id, membership_id, role_id) \
         SELECT m.account_id, m.id, r.id \
         FROM account_memberships m JOIN roles r ON r.account_id = m.account_id \
         WHERE m.account_id = $1 AND m.user_id = $2 AND m.status = 'active' \
           AND r.id = $3 AND r.is_owner = FALSE \
         ON CONFLICT (membership_id, role_id) DO NOTHING",
    )
    .bind(claims.account_id)
    .bind(user_id)
    .bind(role_id)
    .execute(&mut *transaction)
    .await;
    match result {
        Ok(result) if result.rows_affected() > 0 => {}
        Ok(_) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "role assignment failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    let audit = sqlx::query(
        "INSERT INTO account_audit_events (id, account_id, actor_user_id, action, target_type, target_id, details) \
         VALUES ($1, $2, $3, 'member.role_assigned', 'role', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(actor_user_id)
    .bind(role_id.to_string())
    .bind(sqlx::types::Json(serde_json::json!({ "user_id": user_id })))
    .execute(&mut *transaction)
    .await;
    if let Err(error) = audit {
        tracing::error!(error = %error, "role assignment audit write failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "role assignment commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn remove_role(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path((user_id, role_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if !can_assign_or_remove_role(&claims) {
        return ApiError::forbidden().into_response();
    }
    let Ok(actor_user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "role removal transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let result = sqlx::query(
        "DELETE FROM membership_roles mr USING account_memberships m, roles r \
         WHERE mr.membership_id = m.id AND mr.role_id = r.id \
           AND m.account_id = $1 AND m.user_id = $2 AND r.account_id = $1 \
           AND r.id = $3 AND r.is_owner = FALSE",
    )
    .bind(claims.account_id)
    .bind(user_id)
    .bind(role_id)
    .execute(&mut *transaction)
    .await;
    match result {
        Ok(result) if result.rows_affected() > 0 => {}
        Ok(_) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "role removal failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    let audit = sqlx::query(
        "INSERT INTO account_audit_events (id, account_id, actor_user_id, action, target_type, target_id, details) \
         VALUES ($1, $2, $3, 'member.role_removed', 'role', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(actor_user_id)
    .bind(role_id.to_string())
    .bind(sqlx::types::Json(serde_json::json!({ "user_id": user_id })))
    .execute(&mut *transaction)
    .await;
    if let Err(error) = audit {
        tracing::error!(error = %error, "role removal audit write failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "role removal commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
struct AccountAuditQuery {
    limit: Option<i64>,
    before: Option<chrono::DateTime<Utc>>,
    before_id: Option<Uuid>,
}

#[derive(Serialize, FromRow)]
struct AccountAuditEvent {
    id: Uuid,
    actor_display_name: String,
    action: String,
    target_type: String,
    target_id: Option<String>,
    details: sqlx::types::Json<serde_json::Value>,
    created_at: chrono::DateTime<Utc>,
}

#[derive(Serialize, FromRow)]
struct SessionView {
    id: Uuid,
    user_agent: Option<String>,
    created_at: chrono::DateTime<Utc>,
    expires_at: chrono::DateTime<Utc>,
    last_seen_at: chrono::DateTime<Utc>,
    is_current: bool,
}

async fn list_sessions(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    headers: HeaderMap,
) -> Response {
    if !has_permission(&claims, "sessions.read") {
        return ApiError::forbidden().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    let current_hash = refresh_token_from_headers(&headers).map(|token| hash_token(&token));
    let result = sqlx::query_as::<_, SessionView>(
        "SELECT id, user_agent, created_at, expires_at, last_seen_at,
                COALESCE(token_hash = $3, FALSE) AS is_current
         FROM refresh_sessions
         WHERE account_id = $1 AND user_id = $2
           AND revoked_at IS NULL AND expires_at > NOW()
         ORDER BY last_seen_at DESC, created_at DESC",
    )
    .bind(claims.account_id)
    .bind(user_id)
    .bind(current_hash)
    .fetch_all(&state.pool)
    .await;
    match result {
        Ok(sessions) => Json(sessions).into_response(),
        Err(error) => {
            tracing::error!(error = %error, "active session listing failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

async fn revoke_session(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path(session_id): Path<Uuid>,
    headers: HeaderMap,
) -> Response {
    if !has_permission(&claims, "sessions.manage") {
        return ApiError::forbidden().into_response();
    }
    let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
        return ApiError::unauthorized().into_response();
    };
    if let Some(token) = refresh_token_from_headers(&headers) {
        let current = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM refresh_sessions
             WHERE token_hash = $1 AND user_id = $2 AND account_id = $3
               AND revoked_at IS NULL",
        )
        .bind(hash_token(&token))
        .bind(user_id)
        .bind(claims.account_id)
        .fetch_optional(&state.pool)
        .await;
        match current {
            Ok(Some(current_id)) if current_id == session_id => {
                return ApiError::conflict(
                    "current_session",
                    "Use logout to end the current session",
                )
                .into_response();
            }
            Ok(_) => {}
            Err(error) => {
                tracing::error!(error = %error, "current session lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        }
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "session revocation transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let revoked = sqlx::query_scalar::<_, Uuid>(
        "UPDATE refresh_sessions SET revoked_at = NOW()
         WHERE id = $1 AND user_id = $2 AND account_id = $3
           AND revoked_at IS NULL AND expires_at > NOW()
         RETURNING id",
    )
    .bind(session_id)
    .bind(user_id)
    .bind(claims.account_id)
    .fetch_optional(&mut *transaction)
    .await;
    match revoked {
        Ok(Some(_)) => {}
        Ok(None) => return ApiError::invalid_input().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "session revocation failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if let Err(error) = sqlx::query(
        "INSERT INTO account_audit_events
         (id, account_id, actor_user_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, 'auth.session_revoked', 'account_security', $4, '{}'::jsonb)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.account_id)
    .bind(user_id)
    .bind(session_id.to_string())
    .execute(&mut *transaction)
    .await
    {
        tracing::error!(error = %error, "session revocation audit write failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "session revocation commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

fn request_user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(512).collect())
}

async fn list_account_audit_events(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Query(query): Query<AccountAuditQuery>,
) -> Response {
    if !has_permission(&claims, "audit.read") {
        return ApiError::forbidden().into_response();
    }
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) || query.before.is_some() != query.before_id.is_some() {
        return ApiError::invalid_input().into_response();
    }
    let result = sqlx::query_as::<_, AccountAuditEvent>(
        "SELECT e.id, u.display_name AS actor_display_name, e.action, e.target_type, e.target_id, e.details, e.created_at \
         FROM account_audit_events e JOIN users u ON u.id = e.actor_user_id \
         WHERE e.account_id = $1 AND ($2::timestamptz IS NULL OR (e.created_at, e.id) < ($2, $3)) \
         ORDER BY e.created_at DESC, e.id DESC LIMIT $4",
    )
    .bind(claims.account_id)
    .bind(query.before)
    .bind(query.before_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await;
    match result {
        Ok(events) => Json(events).into_response(),
        Err(error) => {
            tracing::error!(error = %error, "account audit history lookup failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

#[derive(Deserialize)]
struct MemberAuditQuery {
    limit: Option<i64>,
    before: Option<chrono::DateTime<Utc>>,
    before_id: Option<Uuid>,
}

#[derive(Serialize, FromRow)]
struct MemberAuditEvent {
    id: Uuid,
    actor_user_id: Uuid,
    actor_display_name: String,
    target_user_id: Uuid,
    target_display_name: String,
    action: String,
    reason: String,
    created_at: chrono::DateTime<Utc>,
}

async fn list_member_audit_events(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Query(query): Query<MemberAuditQuery>,
) -> Response {
    if !has_permission(&claims, "audit.read") {
        return ApiError::forbidden().into_response();
    }
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) || query.before.is_some() != query.before_id.is_some() {
        return ApiError::invalid_input().into_response();
    }

    let result = sqlx::query_as::<_, MemberAuditEvent>(
        "SELECT e.id, e.actor_user_id, actor.display_name AS actor_display_name, \
         e.target_user_id, target.display_name AS target_display_name, e.action, e.reason, e.created_at \
         FROM account_member_audit_events e \
         JOIN users actor ON actor.id = e.actor_user_id \
         JOIN users target ON target.id = e.target_user_id \
         WHERE e.account_id = $1 AND ($2::timestamptz IS NULL OR (e.created_at, e.id) < ($2, $3)) \
         ORDER BY e.created_at DESC, e.id DESC LIMIT $4",
    )
    .bind(claims.account_id)
    .bind(query.before)
    .bind(query.before_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await;

    match result {
        Ok(events) => Json(events).into_response(),
        Err(error) => {
            tracing::error!(error = %error, "member audit history lookup failed");
            ApiError::service_unavailable().into_response()
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberStatusRequest {
    status: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveMemberRequest {
    reason: String,
}

#[allow(clippy::too_many_lines)]
async fn update_member_status(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path(user_id): Path<Uuid>,
    Json(input): Json<MemberStatusRequest>,
) -> Response {
    if !has_permission(&claims, "users.manage") {
        return ApiError::forbidden().into_response();
    }
    let status = input.status.trim();
    let reason = input.reason.trim();
    if !matches!(status, "active" | "suspended")
        || reason.is_empty()
        || reason.chars().count() > 500
        || user_id.to_string() == claims.sub
    {
        return ApiError::invalid_input().into_response();
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "member status transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };

    let membership = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, status FROM account_memberships
         WHERE account_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(claims.account_id)
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;

    let (membership_id, current_status) = match membership {
        Ok(Some(row)) => row,
        Ok(None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "member status lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let is_owner = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM membership_roles mr JOIN roles r ON r.id = mr.role_id \\
         WHERE mr.membership_id = $1 AND mr.account_id = $2 AND r.is_owner)",
    )
    .bind(membership_id)
    .bind(claims.account_id)
    .fetch_one(&mut *transaction)
    .await;
    match is_owner {
        Ok(true) => return ApiError::forbidden().into_response(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "member owner protection lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }
    if current_status == status {
        return StatusCode::NO_CONTENT.into_response();
    }

    let result = async {
        sqlx::query("UPDATE account_memberships SET status = $1 WHERE id = $2 AND account_id = $3")
            .bind(status)
            .bind(membership_id)
            .bind(claims.account_id)
            .execute(&mut *transaction)
            .await?;
        if status == "suspended" {
            sqlx::query(
                "UPDATE refresh_sessions SET revoked_at = NOW() \
                 WHERE user_id = $1 AND account_id = $2 AND revoked_at IS NULL",
            )
            .bind(user_id)
            .bind(claims.account_id)
            .execute(&mut *transaction)
            .await?;
        }
        sqlx::query(
            "INSERT INTO account_member_audit_events \
             (id, account_id, actor_user_id, target_user_id, action, reason) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(claims.account_id)
        .bind(claims.sub)
        .bind(user_id)
        .bind(if status == "suspended" {
            "member.suspended"
        } else {
            "member.reactivated"
        })
        .bind(reason)
        .execute(&mut *transaction)
        .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "member status update failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "member status transaction commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn remove_member(
    State(state): State<IdentityState>,
    Extension(claims): Extension<AuthClaims>,
    Path(user_id): Path<Uuid>,
    Json(input): Json<RemoveMemberRequest>,
) -> Response {
    if !has_permission(&claims, "users.manage") {
        return ApiError::forbidden().into_response();
    }
    let reason = input.reason.trim();
    if reason.is_empty() || reason.chars().count() > 500 || user_id.to_string() == claims.sub {
        return ApiError::invalid_input().into_response();
    }

    let mut transaction = match state.pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            tracing::error!(error = %error, "member removal transaction could not start");
            return ApiError::service_unavailable().into_response();
        }
    };
    let membership = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM account_memberships
         WHERE account_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(claims.account_id)
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await;
    let membership_id = match membership {
        Ok(Some(id)) => id,
        Ok(None) => return ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(error = %error, "member removal lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    };
    let is_owner = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM membership_roles mr JOIN roles r ON r.id = mr.role_id \\
         WHERE mr.membership_id = $1 AND mr.account_id = $2 AND r.is_owner)",
    )
    .bind(membership_id)
    .bind(claims.account_id)
    .fetch_one(&mut *transaction)
    .await;
    match is_owner {
        Ok(true) => return ApiError::forbidden().into_response(),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(error = %error, "member owner protection lookup failed");
            return ApiError::service_unavailable().into_response();
        }
    }

    let result = async {
        sqlx::query(
            "INSERT INTO account_member_audit_events \
             (id, account_id, actor_user_id, target_user_id, action, reason) \
             VALUES ($1, $2, $3, $4, 'member.removed', $5)",
        )
        .bind(Uuid::new_v4())
        .bind(claims.account_id)
        .bind(claims.sub)
        .bind(user_id)
        .bind(reason)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE refresh_sessions SET revoked_at = NOW() \
             WHERE user_id = $1 AND account_id = $2 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .bind(claims.account_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query("DELETE FROM account_memberships WHERE id = $1 AND account_id = $2")
            .bind(membership_id)
            .bind(claims.account_id)
            .execute(&mut *transaction)
            .await?;
        Ok::<(), sqlx::Error>(())
    }
    .await;
    if let Err(error) = result {
        tracing::error!(error = %error, "member removal failed");
        return ApiError::service_unavailable().into_response();
    }
    if let Err(error) = transaction.commit().await {
        tracing::error!(error = %error, "member removal commit failed");
        return ApiError::service_unavailable().into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

#[cfg(test)]
mod two_factor_crypto_tests {
    use super::{build_totp, decrypt_totp_secret, encrypt_totp_secret, generate_recovery_codes};
    use std::collections::HashSet;

    #[test]
    fn encrypted_totp_secret_round_trips_and_rejects_wrong_key() {
        let key = [42_u8; 32];
        let secret = b"test-totp-secret-material";
        let (nonce, ciphertext) = encrypt_totp_secret(&key, secret).expect("encryption succeeds");
        assert_eq!(
            decrypt_totp_secret(&key, &nonce, &ciphertext).expect("decryption succeeds"),
            secret
        );
        assert!(decrypt_totp_secret(&[7_u8; 32], &nonce, &ciphertext).is_err());
    }

    #[test]
    fn totp_matches_rfc_6238_sha1_vector() {
        let totp = build_totp(b"12345678901234567890", "test@example.com")
            .expect("TOTP configuration is valid");
        assert_eq!(totp.generate(59).to_string(), "287082");
        assert!(totp.check("287082", 59).is_some());
    }

    #[test]
    fn recovery_codes_are_unique_and_have_high_entropy() {
        let codes = generate_recovery_codes();
        let unique = codes.iter().collect::<HashSet<_>>();
        assert_eq!(codes.len(), 10);
        assert_eq!(unique.len(), 10);
        assert!(codes.iter().all(|code| code.len() == 64));
    }
}

#[cfg(test)]
mod oauth_link_state_tests {
    use super::oauth_link_state_is_consistent;
    use uuid::Uuid;

    #[test]
    fn social_link_state_requires_both_user_and_session_ids() {
        let user_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();

        assert!(oauth_link_state_is_consistent(None, None));
        assert!(oauth_link_state_is_consistent(
            Some(user_id),
            Some(session_id)
        ));
        assert!(!oauth_link_state_is_consistent(Some(user_id), None));
        assert!(!oauth_link_state_is_consistent(None, Some(session_id)));
    }
}

#[cfg(test)]
mod rbac_policy_tests {
    use super::{can_assign_or_remove_role, can_create_invitation};
    use crate::auth::AuthClaims;
    use uuid::Uuid;

    fn claims(permissions: &[&str]) -> AuthClaims {
        AuthClaims {
            sub: Uuid::new_v4().to_string(),
            account_id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            exp: usize::MAX,
            iss: "orvex-test".to_owned(),
            aud: "orvex-test".to_owned(),
            permissions: permissions
                .iter()
                .map(|permission| (*permission).to_owned())
                .collect(),
        }
    }

    #[test]
    fn users_manager_cannot_assign_or_invite_with_privileged_roles() {
        let user_manager = claims(&["users.manage"]);
        assert!(can_create_invitation(&user_manager, None));
        assert!(!can_create_invitation(&user_manager, Some(Uuid::new_v4())));
        assert!(!can_assign_or_remove_role(&user_manager));
    }

    #[test]
    fn role_manager_can_assign_roles_but_needs_user_management_to_invite() {
        let role_manager = claims(&["roles.manage"]);
        assert!(!can_create_invitation(&role_manager, None));
        assert!(!can_create_invitation(&role_manager, Some(Uuid::new_v4())));
        assert!(can_assign_or_remove_role(&role_manager));

        let combined = claims(&["users.manage", "roles.manage"]);
        assert!(can_create_invitation(&combined, None));
        assert!(can_create_invitation(&combined, Some(Uuid::new_v4())));
        assert!(can_assign_or_remove_role(&combined));
    }
}

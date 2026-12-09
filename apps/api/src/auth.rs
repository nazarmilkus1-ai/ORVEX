use crate::error::ApiError;
use axum::{
    extract::Request,
    http::{HeaderMap, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

const REFRESH_ABSOLUTE_MAX_DAYS: i32 = 90;

#[derive(Clone)]
pub struct AuthState {
    decoding_key: DecodingKey,
    validation: Validation,
    pool: Option<PgPool>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AuthClaims {
    pub sub: String,
    pub account_id: Uuid,
    pub session_id: Uuid,
    pub exp: usize,
    pub iss: String,
    pub aud: String,
    #[serde(default)]
    pub permissions: Vec<String>,
}

impl AuthClaims {
    #[must_use]
    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.iter().any(|granted| granted == permission)
    }
}

impl AuthState {
    #[must_use]
    pub fn new(secret: &[u8], issuer: &str, audience: &str) -> Self {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);
        validation.validate_exp = true;
        Self {
            decoding_key: DecodingKey::from_secret(secret),
            validation,
            pool: None,
        }
    }

    #[must_use]
    pub fn with_pool(secret: &[u8], issuer: &str, audience: &str, pool: PgPool) -> Self {
        let mut state = Self::new(secret, issuer, audience);
        state.pool = Some(pool);
        state
    }

    fn decode(&self, token: &str) -> Result<AuthClaims, ()> {
        let claims = decode::<AuthClaims>(token, &self.decoding_key, &self.validation)
            .map_err(|_| ())?
            .claims;
        if claims.sub.trim().is_empty() {
            return Err(());
        }
        Ok(claims)
    }
}

pub async fn authenticate(
    axum::extract::State(state): axum::extract::State<AuthState>,
    request: Request,
    next: Next,
) -> Response {
    let Some(token) = bearer_token(request.headers()) else {
        return unauthorized();
    };
    let Ok(mut claims) = state.decode(token) else {
        return unauthorized();
    };

    if let Some(pool) = &state.pool {
        let Ok(user_id) = Uuid::parse_str(&claims.sub) else {
            return unauthorized();
        };
        let permissions = sqlx::query_as::<_, (Uuid, Vec<String>)>(
            "SELECT m.id, COALESCE(array_agg(rp.permission_key) FILTER (WHERE rp.permission_key IS NOT NULL), ARRAY[]::text[]) FROM account_memberships m LEFT JOIN membership_roles mr ON mr.membership_id = m.id LEFT JOIN role_permissions rp ON rp.role_id = mr.role_id WHERE m.user_id = $1 AND m.account_id = $2 AND m.status = 'active' AND EXISTS (SELECT 1 FROM refresh_sessions s WHERE s.id = $3 AND s.user_id = m.user_id AND s.account_id = m.account_id AND s.revoked_at IS NULL AND s.expires_at > NOW() AND s.created_at > NOW() - make_interval(days => $4)) GROUP BY m.id",
        )
        .bind(user_id)
        .bind(claims.account_id)
        .bind(claims.session_id)
        .bind(REFRESH_ABSOLUTE_MAX_DAYS)
        .fetch_optional(pool)
        .await;

        match permissions {
            Ok(Some((_membership_id, permissions))) => claims.permissions = permissions,
            Ok(None) => return unauthorized(),
            Err(error) => {
                tracing::error!(error = %error, "live authorization lookup failed");
                return ApiError::service_unavailable().into_response();
            }
        }
    }

    let mut request = request;
    request.extensions_mut().insert(claims);
    next.run(request).await
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?;
    if token.is_empty() || token.contains(char::is_whitespace) {
        return None;
    }
    Some(token)
}

pub fn unauthorized() -> Response {
    ApiError::unauthorized().into_response()
}

pub fn forbidden() -> Response {
    ApiError::forbidden().into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_check_requires_exact_grant() {
        let claims = AuthClaims {
            sub: "user-1".into(),
            account_id: Uuid::nil(),
            session_id: Uuid::nil(),
            exp: 1,
            iss: "orvex".into(),
            aud: "orvex-dashboard".into(),
            permissions: vec!["servers.read".into()],
        };
        assert!(claims.has_permission("servers.read"));
        assert!(!claims.has_permission("servers.manage"));
        assert!(!claims.has_permission("server"));
    }

    #[test]
    fn bearer_header_requires_exact_scheme_and_single_token() {
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            "Bearer abc.def.ghi".parse().expect("valid header"),
        );
        assert_eq!(bearer_token(&headers), Some("abc.def.ghi"));
        headers.insert(AUTHORIZATION, "Basic abc".parse().expect("valid header"));
        assert_eq!(bearer_token(&headers), None);
        headers.insert(
            AUTHORIZATION,
            "Bearer two tokens".parse().expect("valid header"),
        );
        assert_eq!(bearer_token(&headers), None);
    }
}

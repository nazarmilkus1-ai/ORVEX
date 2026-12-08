use axum::{
    Json,
    extract::Request,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone)]
pub struct AuthState {
    decoding_key: DecodingKey,
    validation: Validation,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AuthClaims {
    pub sub: String,
    pub account_id: Uuid,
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
        }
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
    let Ok(claims) = state.decode(token) else {
        return unauthorized();
    };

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
    error_response(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "A valid bearer token is required",
    )
}

pub fn forbidden() -> Response {
    error_response(
        StatusCode::FORBIDDEN,
        "forbidden",
        "The token does not grant this permission",
    )
}

fn error_response(status: StatusCode, code: &'static str, message: &'static str) -> Response {
    (
        status,
        Json(ErrorEnvelope {
            error: ErrorBody { code, message },
        }),
    )
        .into_response()
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_check_requires_exact_grant() {
        let claims = AuthClaims {
            sub: "user-1".into(),
            account_id: Uuid::nil(),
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

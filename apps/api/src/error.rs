use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
}

impl ApiError {
    pub(crate) const fn invalid_input() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_input",
            message: "The request contains invalid input",
        }
    }

    pub(crate) const fn invalid_or_expired_token() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_or_expired_token",
            message: "The token is invalid, expired or already used",
        }
    }

    pub(crate) const fn conflict(code: &'static str, message: &'static str) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            code,
            message,
        }
    }

    pub(crate) const fn unauthorized() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "A valid bearer token is required",
        }
    }

    pub(crate) const fn forbidden() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "forbidden",
            message: "The token does not grant this permission",
        }
    }

    pub(crate) const fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "not_found",
            message: "The requested resource was not found",
        }
    }

    pub(crate) const fn service_unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "service_unavailable",
            message: "The service is temporarily unavailable",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorEnvelope {
                error: ErrorBody {
                    code: self.code,
                    message: self.message,
                },
            }),
        )
            .into_response()
    }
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

    #[tokio::test]
    async fn every_api_error_uses_the_stable_json_contract() {
        let cases = [
            (
                ApiError::invalid_input(),
                StatusCode::BAD_REQUEST,
                "invalid_input",
            ),
            (
                ApiError::invalid_or_expired_token(),
                StatusCode::BAD_REQUEST,
                "invalid_or_expired_token",
            ),
            (
                ApiError::unauthorized(),
                StatusCode::UNAUTHORIZED,
                "unauthorized",
            ),
            (ApiError::forbidden(), StatusCode::FORBIDDEN, "forbidden"),
            (ApiError::not_found(), StatusCode::NOT_FOUND, "not_found"),
            (
                ApiError::service_unavailable(),
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable",
            ),
            (
                ApiError::conflict("email_already_registered", "Email already registered"),
                StatusCode::CONFLICT,
                "email_already_registered",
            ),
        ];

        for (error, expected_status, expected_code) in cases {
            let response = error.into_response();
            assert_eq!(response.status(), expected_status);
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("error response body should be readable");
            let json: serde_json::Value =
                serde_json::from_slice(&body).expect("error response should be valid JSON");
            let error = json["error"]
                .as_object()
                .expect("error object should exist");
            assert_eq!(
                error.len(),
                2,
                "error object must contain only code and message"
            );
            assert_eq!(error["code"], expected_code);
            assert!(
                error["message"]
                    .as_str()
                    .is_some_and(|message| !message.is_empty())
            );
        }
    }

    #[test]
    fn errors_use_expected_http_statuses() {
        assert_eq!(
            ApiError::not_found().into_response().status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ApiError::service_unavailable().into_response().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }
}

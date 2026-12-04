//! One error shape for every failure the API returns.
//!
//! Clients always get a JSON body `{"code": "...", "message": "..."}` with a
//! matching HTTP status. `code` is a stable, machine-readable string (safe to
//! `match` on in client code); `message` is for humans and may change.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

/// The JSON body of every error response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
}

/// An error that a handler can return; axum turns it into a response.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    /// Build an error from its three parts.
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        ApiError {
            status,
            code,
            message: message.into(),
        }
    }

    /// 404: the client asked for something that does not exist.
    pub fn not_found(message: impl Into<String>) -> Self {
        ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", message)
    }

    /// 405: the path exists but not with this HTTP method (e.g. POST /v1/health).
    pub fn method_not_allowed(message: impl Into<String>) -> Self {
        ApiError::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "METHOD_NOT_ALLOWED",
            message,
        )
    }
}

impl IntoResponse for ApiError {
    /// Turn the error into an HTTP response: status code plus JSON body.
    fn into_response(self) -> Response {
        let body = ErrorBody {
            code: self.code.to_string(),
            message: self.message,
        };
        (self.status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_found_has_status_and_code() {
        let error = ApiError::not_found("no such thing");
        assert_eq!(error.status, StatusCode::NOT_FOUND);
        assert_eq!(error.code, "NOT_FOUND");
        assert_eq!(error.message, "no such thing");
    }

    #[test]
    fn method_not_allowed_has_status_and_code() {
        let error = ApiError::method_not_allowed("use GET");
        assert_eq!(error.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(error.code, "METHOD_NOT_ALLOWED");
    }

    #[test]
    fn into_response_keeps_the_status_and_sends_json() {
        let response = ApiError::new(StatusCode::BAD_REQUEST, "BAD_THING", "nope").into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let content_type = response.headers()["content-type"].to_str().unwrap();
        assert_eq!(content_type, "application/json");
    }
}

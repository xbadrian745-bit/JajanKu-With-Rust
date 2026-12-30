use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use jajanku_domain::DomainError;
use serde_json::json;

#[derive(Debug)]
pub enum ApiError {
    Domain(DomainError),
    BadRequest(String),
    Unauthorized,
    NotFound(String),
    TooManyAttempts,
    Internal(String),
}

impl From<DomainError> for ApiError {
    fn from(e: DomainError) -> Self {
        Self::Domain(e)
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Internal(format!("sqlite: {e}"))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        Self::Internal(format!("json: {e}"))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            Self::Domain(DomainError::Invalid(m)) | Self::BadRequest(m) => {
                (StatusCode::BAD_REQUEST, json!({ "error": m }))
            }
            Self::Domain(DomainError::NotFound(m)) | Self::NotFound(m) => {
                (StatusCode::NOT_FOUND, json!({ "error": m }))
            }
            Self::Domain(DomainError::Conflict(m)) => (StatusCode::CONFLICT, json!({ "error": m })),
            Self::Domain(DomainError::CartIssues(issues)) => (
                StatusCode::CONFLICT,
                json!({ "error": "Periksa keranjang sebelum melanjutkan.", "issues": issues }),
            ),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                json!({ "error": "Masuk sebagai penjual dulu." }),
            ),
            Self::TooManyAttempts => (
                StatusCode::TOO_MANY_REQUESTS,
                json!({ "error": "Terlalu banyak percobaan. Coba lagi sebentar." }),
            ),
            Self::Internal(detail) => {
                eprintln!("kesalahan server: {detail}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "Terjadi kesalahan di server." }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

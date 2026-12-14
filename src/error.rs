use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use thiserror::Error;
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Invalid request: {0}")]
    BadRequest(String),
    #[error("Email or password is incorrect, or the verification challenge is invalid or expired")]
    Unauthorized,
    #[error("Your account does not have permission to perform this action")]
    Forbidden,
    #[error("The requested resource was not found")]
    NotFound,
    #[error("Conflict: {0}")]
    Conflict(String),
    #[error("Too many verification attempts. Start login again.")]
    TooManyAttempts,
    #[error("Database operation failed")]
    Database(#[from] sqlx::Error),
    #[error("Password hashing failed")]
    PasswordHash,
    #[error("Token creation failed")]
    Token,
    #[error("Email delivery failed")]
    Email,
    #[error("Internal server error")]
    Internal,
}
#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "BAD_REQUEST"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "FORBIDDEN"),
            Self::NotFound => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            Self::TooManyAttempts => (StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_ATTEMPTS"),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR"),
        };
        if status.is_server_error() {
            tracing::error!(error=%self,"request failed")
        }
        (
            status,
            Json(ErrorBody {
                code,
                message: self.to_string(),
            }),
        )
            .into_response()
    }
}

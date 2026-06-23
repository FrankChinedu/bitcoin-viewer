// Shared error type used by every route handler.
//
// WHY a shared module?
// If AppError lived inside network.rs, every other route file would have to
// `use crate::routes::network::AppError` — coupling unrelated modules together.
// Moving it here makes the dependency clear: routes depend on error, not on
// each other.
use axum::http::StatusCode;

pub struct AppError(pub anyhow::Error);

// WHY implement IntoResponse?
// Axum requires every handler return type to implement IntoResponse.
// Our handlers return Result<Json<T>, AppError>. Axum calls into_response()
// on the Err variant when the handler fails, turning it into an HTTP response.
impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            // {:#} prints the full anyhow error chain including every
            // .context() message we attached — useful in development.
            // In production you'd log self.0 and return a generic message.
            format!("error: {:#}", self.0),
        )
            .into_response()
    }
}

// WHY the generic From impl?
// The ? operator desugars to: return Err(From::from(e)).
// This generic impl means ? works on ANY error type that anyhow can wrap —
// both our RPC errors (anyhow::Error) and Tokio's JoinError from
// spawn_blocking, without needing separate conversions.
impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

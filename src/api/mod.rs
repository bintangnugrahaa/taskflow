pub mod auth;
pub mod boards;
pub mod cards;
pub mod lists;
pub mod members;

#[cfg(feature = "ssr")]
fn pool_from_ctx() -> Result<sqlx::PgPool, crate::server::AppError> {
    leptos::prelude::use_context::<sqlx::PgPool>().ok_or_else(|| {
        crate::server::AppError::Internal("missing database pool in context".to_string())
    })
}

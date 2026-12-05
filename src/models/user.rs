use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Public user profile returned across API boundaries (never includes `password_hash`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct UserDto {
    pub id: Uuid,
    pub name: String,
    pub email: String,
}

/// Compact user reference without email for cards, comments, and notifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct UserRef {
    pub id: Uuid,
    pub name: String,
}

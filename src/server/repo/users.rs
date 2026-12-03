use sqlx::PgPool;
use uuid::Uuid;

use crate::{models::UserDto, server::AppError};

/// Internal user row including `password_hash` for authentication verification only.
#[derive(Debug, Clone)]
pub struct UserAuthRecord {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
}

impl From<UserAuthRecord> for UserDto {
    fn from(record: UserAuthRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            email: record.email,
        }
    }
}

/// Normalizes an email address using `lower(trim(email))` before storage or lookup.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Inserts a new user with normalized lowercase email and returns the public `UserDto`.
pub async fn create(
    pool: &PgPool,
    name: &str,
    email: &str,
    password_hash: &str,
) -> Result<UserDto, AppError> {
    let email = normalize_email(email);

    sqlx::query_as!(
        UserDto,
        r#"
        INSERT INTO users (name, email, password_hash)
        VALUES ($1, $2, $3)
        RETURNING id, name, email
        "#,
        name,
        email,
        password_hash,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from)
}

/// Looks up a user by normalized email for password verification.
pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<UserAuthRecord>, AppError> {
    let email = normalize_email(email);

    sqlx::query_as!(
        UserAuthRecord,
        r#"
        SELECT id, name, email, password_hash
        FROM users
        WHERE email = $1
        "#,
        email,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Looks up a user's public profile by `id`.
pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<UserDto>, AppError> {
    sqlx::query_as!(
        UserDto,
        r#"
        SELECT id, name, email
        FROM users
        WHERE id = $1
        "#,
        id,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

#[cfg(test)]
mod tests {
    use super::normalize_email;

    #[test]
    fn normalizes_email_with_trim_and_lowercase() {
        assert_eq!(
            normalize_email("  Ani.Wijaya@Example.COM \n\t"),
            "ani.wijaya@example.com"
        );
    }
}

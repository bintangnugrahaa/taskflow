use std::fmt;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{models::UserDto, server::AppError};

/// Internal user row including `password_hash` for authentication verification only.
#[derive(Clone)]
pub struct UserAuthRecord {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
}

impl fmt::Debug for UserAuthRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserAuthRecord")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("email", &self.email)
            .field("password_hash", &"[REDACTED]")
            .finish()
    }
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
    use uuid::Uuid;

    use super::{UserAuthRecord, normalize_email};

    #[test]
    fn normalizes_email_with_trim_and_lowercase() {
        assert_eq!(
            normalize_email("  Ani.Wijaya@Example.COM \n\t"),
            "ani.wijaya@example.com"
        );
    }

    #[test]
    fn debug_redacts_password_hash_on_user_auth_record() {
        let hash = "$argon2id$v=19$m=19456,t=2,p=1$salt$digest";
        let record = UserAuthRecord {
            id: Uuid::nil(),
            name: "Ani".to_string(),
            email: "ani@example.com".to_string(),
            password_hash: hash.to_string(),
        };

        let formatted = format!("{record:?}");
        assert!(!formatted.contains(hash));
        assert!(formatted.contains("[REDACTED]"));
    }
}

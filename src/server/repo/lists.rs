use sqlx::PgPool;
use uuid::Uuid;

use crate::{models::ListDto, server::AppError};

/// Lists all lists on `board_id`, ordered ascending by `position`.
pub async fn list_by_board(pool: &PgPool, board_id: Uuid) -> Result<Vec<ListDto>, AppError> {
    sqlx::query_as!(
        ListDto,
        r#"
        SELECT id, board_id, name, position
        FROM lists
        WHERE board_id = $1
        ORDER BY position ASC, created_at ASC, id ASC
        "#,
        board_id,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// Returns the owning `board_id` for `list_id`, or `None` if the list does not exist.
pub async fn board_id_of(pool: &PgPool, list_id: Uuid) -> Result<Option<Uuid>, AppError> {
    sqlx::query_scalar!(
        r#"
        SELECT board_id
        FROM lists
        WHERE id = $1
        "#,
        list_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Inserts a new list into `board_id` and returns the created [`ListDto`].
pub async fn create(
    pool: &PgPool,
    board_id: Uuid,
    name: &str,
    position: f64,
) -> Result<ListDto, AppError> {
    sqlx::query_as!(
        ListDto,
        r#"
        INSERT INTO lists (board_id, name, position)
        VALUES ($1, $2, $3)
        RETURNING id, board_id, name, position
        "#,
        board_id,
        name,
        position,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from)
}

/// Renames `list_id` and updates `updated_at`, returning `None` if the list no longer exists.
pub async fn rename(pool: &PgPool, list_id: Uuid, name: &str) -> Result<Option<ListDto>, AppError> {
    sqlx::query_as!(
        ListDto,
        r#"
        UPDATE lists
        SET name = $2, updated_at = now()
        WHERE id = $1
        RETURNING id, board_id, name, position
        "#,
        list_id,
        name,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Updates the `position` and `updated_at` of `list_id`, returning `None` if missing.
pub async fn move_to(
    pool: &PgPool,
    list_id: Uuid,
    position: f64,
) -> Result<Option<ListDto>, AppError> {
    sqlx::query_as!(
        ListDto,
        r#"
        UPDATE lists
        SET position = $2, updated_at = now()
        WHERE id = $1
        RETURNING id, board_id, name, position
        "#,
        list_id,
        position,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Deletes `list_id` permanently (cards and comments cascade).
pub async fn delete(pool: &PgPool, list_id: Uuid) -> Result<bool, AppError> {
    let result = sqlx::query!(
        r#"
        DELETE FROM lists
        WHERE id = $1
        "#,
        list_id,
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    models::{BoardInfo, BoardSummary},
    server::AppError,
};

/// Lists all boards where `user_id` is a member, ordered newest first.
pub async fn list_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<BoardSummary>, AppError> {
    sqlx::query_as!(
        BoardSummary,
        r#"
        SELECT
            b.id,
            b.name,
            b.description,
            bm.role AS my_role,
            (SELECT count(*) FROM board_members WHERE board_id = b.id) AS "member_count!",
            b.created_at
        FROM boards b
        JOIN board_members bm ON bm.board_id = b.id
        WHERE bm.user_id = $1
        ORDER BY b.created_at DESC, b.id DESC
        "#,
        user_id,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// Creates a board and inserts its creator as `'owner'` inside a single transaction.
pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    description: Option<&str>,
) -> Result<BoardSummary, AppError> {
    let mut tx = pool.begin().await?;

    let board = sqlx::query!(
        r#"
        INSERT INTO boards (name, description, created_by)
        VALUES ($1, $2, $3)
        RETURNING id, name, description, created_at
        "#,
        name,
        description,
        user_id,
    )
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO board_members (board_id, user_id, role)
        VALUES ($1, $2, 'owner')
        "#,
        board.id,
        user_id,
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(BoardSummary {
        id: board.id,
        name: board.name,
        description: board.description,
        my_role: "owner".to_string(),
        member_count: 1,
        created_at: board.created_at,
    })
}

/// Loads core metadata (`id`, `name`, `description`) for `board_id`.
pub async fn find_info(pool: &PgPool, board_id: Uuid) -> Result<Option<BoardInfo>, AppError> {
    sqlx::query_as!(
        BoardInfo,
        r#"
        SELECT id, name, description
        FROM boards
        WHERE id = $1
        "#,
        board_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Updates a board's `name`, `description`, and `updated_at`, returning the updated summary for `user_id`.
pub async fn update(
    pool: &PgPool,
    board_id: Uuid,
    user_id: Uuid,
    name: &str,
    description: Option<&str>,
) -> Result<Option<BoardSummary>, AppError> {
    sqlx::query_as!(
        BoardSummary,
        r#"
        WITH updated AS (
            UPDATE boards
            SET name = $2, description = $3, updated_at = now()
            WHERE id = $1
            RETURNING id, name, description, created_at
        )
        SELECT
            u.id,
            u.name,
            u.description,
            bm.role AS my_role,
            (SELECT count(*) FROM board_members WHERE board_id = u.id) AS "member_count!",
            u.created_at
        FROM updated u
        JOIN board_members bm ON bm.board_id = u.id AND bm.user_id = $4
        "#,
        board_id,
        name,
        description,
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Deletes a board permanently (`board_members` and child tables cascade).
pub async fn delete(pool: &PgPool, board_id: Uuid) -> Result<bool, AppError> {
    let result = sqlx::query!(
        r#"
        DELETE FROM boards
        WHERE id = $1
        "#,
        board_id,
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

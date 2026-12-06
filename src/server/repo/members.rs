use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{models::MemberDto, server::AppError};

/// Lists all members of `board_id`, ordered owner first, then members, then viewers.
pub async fn list_by_board(pool: &PgPool, board_id: Uuid) -> Result<Vec<MemberDto>, AppError> {
    sqlx::query_as!(
        MemberDto,
        r#"
        SELECT
            bm.user_id,
            u.name,
            u.email,
            bm.role
        FROM board_members bm
        JOIN users u ON u.id = bm.user_id
        WHERE bm.board_id = $1
        ORDER BY
            CASE bm.role
                WHEN 'owner' THEN 0
                WHEN 'member' THEN 1
                ELSE 2
            END,
            bm.created_at ASC,
            u.name ASC
        "#,
        board_id,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// Returns a member's raw role on `board_id`, or `None` if not a member.
pub async fn find_role(
    pool: &PgPool,
    board_id: Uuid,
    user_id: Uuid,
) -> Result<Option<String>, AppError> {
    sqlx::query_scalar!(
        r#"
        SELECT role
        FROM board_members
        WHERE board_id = $1 AND user_id = $2
        "#,
        board_id,
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Inserts a board member and returns their [`MemberDto`].
pub async fn add(
    pool: &PgPool,
    board_id: Uuid,
    user_id: Uuid,
    role: &str,
) -> Result<MemberDto, AppError> {
    sqlx::query_as!(
        MemberDto,
        r#"
        WITH inserted AS (
            INSERT INTO board_members (board_id, user_id, role)
            VALUES ($1, $2, $3)
            RETURNING user_id, role
        )
        SELECT
            i.user_id AS "user_id!",
            u.name,
            u.email,
            i.role AS "role!"
        FROM inserted i
        JOIN users u ON u.id = i.user_id
        "#,
        board_id,
        user_id,
        role,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from)
}

/// Updates a non-owner member's role and clears their card assignees on `board_id` when
/// downgraded to `"viewer"` inside the same transaction.
pub async fn set_role(
    pool: &PgPool,
    board_id: Uuid,
    user_id: Uuid,
    role: &str,
) -> Result<Option<MemberDto>, AppError> {
    let mut tx = pool.begin().await?;

    let updated = sqlx::query_as!(
        MemberDto,
        r#"
        WITH updated AS (
            UPDATE board_members
            SET role = $3
            WHERE board_id = $1 AND user_id = $2 AND role <> 'owner'
            RETURNING user_id, role
        )
        SELECT
            up.user_id AS "user_id!",
            u.name,
            u.email,
            up.role AS "role!"
        FROM updated up
        JOIN users u ON u.id = up.user_id
        "#,
        board_id,
        user_id,
        role,
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(member) = updated else {
        tx.rollback().await?;
        return Ok(None);
    };

    if role == "viewer" {
        clear_board_card_assignees(&mut tx, board_id, user_id).await?;
    }

    tx.commit().await?;
    Ok(Some(member))
}

/// Removes a non-owner member from `board_id` and clears their card assignees on that board
/// inside the same transaction.
pub async fn remove(pool: &PgPool, board_id: Uuid, user_id: Uuid) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;

    let result = sqlx::query!(
        r#"
        DELETE FROM board_members
        WHERE board_id = $1 AND user_id = $2 AND role <> 'owner'
        "#,
        board_id,
        user_id,
    )
    .execute(&mut *tx)
    .await?;

    if result.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(false);
    }

    clear_board_card_assignees(&mut tx, board_id, user_id).await?;

    tx.commit().await?;
    Ok(true)
}

async fn clear_board_card_assignees(
    conn: &mut PgConnection,
    board_id: Uuid,
    user_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE cards
        SET assignee_id = NULL, updated_at = now()
        WHERE board_id = $1 AND assignee_id = $2
        "#,
        board_id,
        user_id,
    )
    .execute(conn)
    .await?;

    Ok(())
}

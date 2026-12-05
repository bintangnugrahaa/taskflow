use sqlx::PgPool;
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

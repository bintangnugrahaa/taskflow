use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    models::{CardDetail, CardSummary, UserRef},
    server::AppError,
};

struct CardSummaryRow {
    id: Uuid,
    list_id: Uuid,
    title: String,
    position: f64,
    assignee_id: Option<Uuid>,
    assignee_name: Option<String>,
}

impl CardSummaryRow {
    fn into_dto(self) -> CardSummary {
        CardSummary {
            id: self.id,
            list_id: self.list_id,
            title: self.title,
            position: self.position,
            assignee: user_ref_opt(self.assignee_id, self.assignee_name),
            // TODO(T-040): count comments from comments table
            comment_count: 0,
        }
    }
}

struct CardDetailRow {
    id: Uuid,
    board_id: Uuid,
    list_id: Uuid,
    title: String,
    description: String,
    position: f64,
    assignee_id: Option<Uuid>,
    assignee_name: Option<String>,
    created_by_id: Uuid,
    created_by_name: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl CardDetailRow {
    fn into_dto(self) -> CardDetail {
        CardDetail {
            id: self.id,
            board_id: self.board_id,
            list_id: self.list_id,
            title: self.title,
            description: self.description,
            position: self.position,
            assignee: user_ref_opt(self.assignee_id, self.assignee_name),
            created_by: UserRef {
                id: self.created_by_id,
                name: self.created_by_name,
            },
            created_at: self.created_at,
            updated_at: self.updated_at,
            // TODO(T-040): populate comments in CardDetail
            comments: Vec::new(),
        }
    }
}

fn user_ref_opt(id: Option<Uuid>, name: Option<String>) -> Option<UserRef> {
    match (id, name) {
        (Some(id), Some(name)) => Some(UserRef { id, name }),
        _ => None,
    }
}

/// Returns the owning `board_id` for `card_id`, or `None` if the card does not exist.
pub async fn board_id_of(pool: &PgPool, card_id: Uuid) -> Result<Option<Uuid>, AppError> {
    sqlx::query_scalar!(
        r#"
        SELECT board_id
        FROM cards
        WHERE id = $1
        "#,
        card_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

/// Lists all cards on `board_id`, ordered ascending by `position`.
pub async fn list_by_board(pool: &PgPool, board_id: Uuid) -> Result<Vec<CardSummary>, AppError> {
    let rows = sqlx::query_as!(
        CardSummaryRow,
        r#"
        SELECT
            c.id,
            c.list_id,
            c.title,
            c.position,
            c.assignee_id,
            u.name AS "assignee_name?"
        FROM cards c
        LEFT JOIN users u ON u.id = c.assignee_id
        WHERE c.board_id = $1
        ORDER BY c.position ASC, c.created_at ASC, c.id ASC
        "#,
        board_id,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(CardSummaryRow::into_dto).collect())
}

/// Inserts a new card into `list_id` (deriving `board_id` server-side) and returns [`CardSummary`].
pub async fn create(
    pool: &PgPool,
    board_id: Uuid,
    list_id: Uuid,
    created_by: Uuid,
    title: &str,
    position: f64,
) -> Result<CardSummary, AppError> {
    let row = sqlx::query!(
        r#"
        INSERT INTO cards (board_id, list_id, title, position, created_by)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, list_id, title, position
        "#,
        board_id,
        list_id,
        title,
        position,
        created_by,
    )
    .fetch_one(pool)
    .await?;

    Ok(CardSummary {
        id: row.id,
        list_id: row.list_id,
        title: row.title,
        position: row.position,
        assignee: None,
        // TODO(T-040): count comments from comments table
        comment_count: 0,
    })
}

/// Loads full details of `card_id`, or `None` if it does not exist.
pub async fn find_detail(pool: &PgPool, card_id: Uuid) -> Result<Option<CardDetail>, AppError> {
    let row = sqlx::query_as!(
        CardDetailRow,
        r#"
        SELECT
            c.id,
            c.board_id,
            c.list_id,
            c.title,
            c.description,
            c.position,
            c.assignee_id,
            assignee.name AS "assignee_name?",
            c.created_by AS created_by_id,
            creator.name AS created_by_name,
            c.created_at,
            c.updated_at
        FROM cards c
        JOIN users creator ON creator.id = c.created_by
        LEFT JOIN users assignee ON assignee.id = c.assignee_id
        WHERE c.id = $1
        "#,
        card_id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(CardDetailRow::into_dto))
}

/// Updates a card's `title`, `description`, and `updated_at`, returning `None` if missing.
pub async fn update(
    pool: &PgPool,
    card_id: Uuid,
    title: &str,
    description: &str,
) -> Result<Option<CardDetail>, AppError> {
    let row = sqlx::query_as!(
        CardDetailRow,
        r#"
        WITH updated AS (
            UPDATE cards
            SET title = $2, description = $3, updated_at = now()
            WHERE id = $1
            RETURNING id, board_id, list_id, title, description, position, assignee_id, created_by, created_at, updated_at
        )
        SELECT
            u.id AS "id!",
            u.board_id AS "board_id!",
            u.list_id AS "list_id!",
            u.title AS "title!",
            u.description AS "description!",
            u.position AS "position!",
            u.assignee_id,
            assignee.name AS "assignee_name?",
            u.created_by AS "created_by_id!",
            creator.name AS created_by_name,
            u.created_at AS "created_at!",
            u.updated_at AS "updated_at!"
        FROM updated u
        JOIN users creator ON creator.id = u.created_by
        LEFT JOIN users assignee ON assignee.id = u.assignee_id
        "#,
        card_id,
        title,
        description,
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(CardDetailRow::into_dto))
}

/// Moves `card_id` to `list_id` at `position` and updates `updated_at`.
///
/// The composite foreign key `(list_id, board_id) REFERENCES lists (id, board_id)` prevents
/// moving a card to a list belonging to a different board at the database layer as well.
pub async fn move_to(
    pool: &PgPool,
    card_id: Uuid,
    list_id: Uuid,
    position: f64,
) -> Result<Option<CardSummary>, AppError> {
    let row = sqlx::query_as!(
        CardSummaryRow,
        r#"
        WITH updated AS (
            UPDATE cards
            SET list_id = $2, position = $3, updated_at = now()
            WHERE id = $1
            RETURNING id, list_id, title, position, assignee_id
        )
        SELECT
            u.id AS "id!",
            u.list_id AS "list_id!",
            u.title AS "title!",
            u.position AS "position!",
            u.assignee_id,
            assignee.name AS "assignee_name?"
        FROM updated u
        LEFT JOIN users assignee ON assignee.id = u.assignee_id
        "#,
        card_id,
        list_id,
        position,
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(CardSummaryRow::into_dto))
}

/// Updates `card_id`'s `assignee_id` (`None` clears the assignee) and `updated_at`.
pub async fn assign(
    pool: &PgPool,
    card_id: Uuid,
    assignee_id: Option<Uuid>,
) -> Result<Option<CardSummary>, AppError> {
    let row = sqlx::query_as!(
        CardSummaryRow,
        r#"
        WITH updated AS (
            UPDATE cards
            SET assignee_id = $2, updated_at = now()
            WHERE id = $1
            RETURNING id, list_id, title, position, assignee_id
        )
        SELECT
            u.id AS "id!",
            u.list_id AS "list_id!",
            u.title AS "title!",
            u.position AS "position!",
            u.assignee_id,
            assignee.name AS "assignee_name?"
        FROM updated u
        LEFT JOIN users assignee ON assignee.id = u.assignee_id
        "#,
        card_id,
        assignee_id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(CardSummaryRow::into_dto))
}

/// Permanently deletes `card_id` (comments cascade).
pub async fn delete(pool: &PgPool, card_id: Uuid) -> Result<bool, AppError> {
    let result = sqlx::query!(
        r#"
        DELETE FROM cards
        WHERE id = $1
        "#,
        card_id,
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

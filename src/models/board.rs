use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::CardSummary;

/// Summary of a board returned in `/boards` listing, creation, and update responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct BoardSummary {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub my_role: String,
    pub member_count: i64,
    pub created_at: DateTime<Utc>,
}

/// Board member entry included in [`BoardDetail`] and member management responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct MemberDto {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
}

/// Core board metadata nested inside [`BoardDetail`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct BoardInfo {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
}

/// Ordered list column returned by `POST /api/lists/*`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct ListDto {
    pub id: Uuid,
    pub board_id: Uuid,
    pub name: String,
    pub position: f64,
}

/// Ordered list column with its ordered cards inside [`BoardDetail`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardList {
    pub id: Uuid,
    pub name: String,
    pub position: f64,
    pub cards: Vec<CardSummary>,
}

/// Full board payload returned by `POST /api/boards/get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardDetail {
    pub board: BoardInfo,
    pub my_role: String,
    pub members: Vec<MemberDto>,
    pub lists: Vec<BoardList>,
}

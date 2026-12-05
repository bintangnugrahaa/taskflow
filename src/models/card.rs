use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::UserRef;

/// Card summary displayed inside a list column on a board.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardSummary {
    pub id: Uuid,
    pub list_id: Uuid,
    pub title: String,
    pub position: f64,
    pub assignee: Option<UserRef>,
    pub comment_count: i64,
}

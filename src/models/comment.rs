use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::UserRef;

/// Comment entry returned inside [`super::CardDetail`], ordered oldest to newest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentDto {
    pub id: Uuid,
    pub card_id: Uuid,
    pub author: UserRef,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

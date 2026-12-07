use leptos::{prelude::*, server_fn::codec::Json};
use uuid::Uuid;

use crate::models::{CardDetail, CardSummary};

#[cfg(feature = "ssr")]
mod ssr {
    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::server::{
        AppError,
        authz::{self, BoardAction},
        repo,
    };

    /// Resolves the board containing `card_id` and verifies `user_id` is authorized for `action`.
    pub async fn require_card_action(
        pool: &PgPool,
        user_id: Uuid,
        card_id: Uuid,
        action: BoardAction,
    ) -> Result<Uuid, AppError> {
        let board_id = repo::cards::board_id_of(pool, card_id)
            .await?
            .ok_or(AppError::NotFound)?;
        authz::require_action(pool, user_id, board_id, action).await?;
        Ok(board_id)
    }
}

/// Creates a new card inside `list_id` (deriving `board_id` from the list); requires `"member"` or `"owner"`.
#[server(prefix = "/api", endpoint = "cards/create", input = Json, output = Json)]
pub async fn create_card(
    list_id: Uuid,
    title: String,
    position: f64,
) -> Result<CardSummary, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, BoardAction},
        repo,
        validation::{CardTitleInput, validate_input, validate_position},
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    let board_id = repo::lists::board_id_of(&pool, list_id)
        .await?
        .ok_or(AppError::NotFound)?;
    authz::require_action(&pool, user.id, board_id, BoardAction::CreateCard).await?;

    let input = CardTitleInput::new(title);
    validate_input(&input)?;
    let position = validate_position(position)?;

    let card =
        repo::cards::create(&pool, board_id, list_id, user.id, &input.title, position).await?;
    Ok(card)
}

/// Loads full card details (comments populated in T-040); accessible to any board member including `"viewer"`.
#[server(prefix = "/api", endpoint = "cards/get", input = Json, output = Json)]
pub async fn get_card(card_id: Uuid) -> Result<CardDetail, ServerFnError> {
    use crate::server::{AppError, auth, authz::BoardAction, repo};

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    ssr::require_card_action(&pool, user.id, card_id, BoardAction::GetCard).await?;

    let card = repo::cards::find_detail(&pool, card_id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(card)
}

/// Updates a card's title and description; requires `"member"` or `"owner"` role on its board.
#[server(prefix = "/api", endpoint = "cards/update", input = Json, output = Json)]
pub async fn update_card(
    card_id: Uuid,
    title: String,
    description: String,
) -> Result<CardDetail, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::BoardAction,
        repo,
        validation::{CardUpdateInput, validate_input},
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    ssr::require_card_action(&pool, user.id, card_id, BoardAction::UpdateCard).await?;

    let input = CardUpdateInput::new(title, description);
    validate_input(&input)?;

    let card = repo::cards::update(&pool, card_id, &input.title, &input.description)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(card)
}

/// Moves a card to `list_id` (must belong to the same board) at `position`; requires `"member"` or `"owner"`.
#[server(prefix = "/api", endpoint = "cards/move", input = Json, output = Json)]
pub async fn move_card(
    card_id: Uuid,
    list_id: Uuid,
    position: f64,
) -> Result<CardSummary, ServerFnError> {
    use crate::server::{AppError, auth, authz::BoardAction, repo, validation::validate_position};

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    let board_id = ssr::require_card_action(&pool, user.id, card_id, BoardAction::MoveCard).await?;

    let position = validate_position(position)?;
    let target_board_id = repo::lists::board_id_of(&pool, list_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if target_board_id != board_id {
        return Err(AppError::Validation(
            "List tujuan harus berada di board yang sama".to_string(),
        )
        .into());
    }

    let card = repo::cards::move_to(&pool, card_id, list_id, position)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(card)
}

/// Assigns or unassigns (`None`) a card; assignee must be a board `"owner"` or `"member"`.
#[server(prefix = "/api", endpoint = "cards/assign", input = Json, output = Json)]
pub async fn assign_card(
    card_id: Uuid,
    assignee_id: Option<Uuid>,
) -> Result<CardSummary, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, BoardAction, Role},
        repo,
    };

    let actor = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    let board_id =
        ssr::require_card_action(&pool, actor.id, card_id, BoardAction::AssignCard).await?;

    if let Some(target_user_id) = assignee_id {
        let target_role = repo::members::find_role(&pool, board_id, target_user_id)
            .await?
            .map(|raw| {
                Role::parse(&raw).ok_or_else(|| {
                    AppError::Internal(format!("unexpected board_members.role value: {raw}"))
                })
            })
            .transpose()?;

        if !authz::can_be_card_assignee(target_role) {
            return Err(
                AppError::Validation("Assignee harus owner atau member board".to_string()).into(),
            );
        }
    }

    let card = repo::cards::assign(&pool, card_id, assignee_id)
        .await?
        .ok_or(AppError::NotFound)?;

    // TODO(T-052): notify new assignee_id (assigned_to_card) when Some(id) and id != actor.id
    Ok(card)
}

/// Permanently deletes a card and cascades to its comments; requires `"member"` or `"owner"`.
#[server(prefix = "/api", endpoint = "cards/delete", input = Json, output = Json)]
pub async fn delete_card(card_id: Uuid) -> Result<(), ServerFnError> {
    use crate::server::{AppError, auth, authz::BoardAction, repo};

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    ssr::require_card_action(&pool, user.id, card_id, BoardAction::DeleteCard).await?;

    if !repo::cards::delete(&pool, card_id).await? {
        return Err(AppError::NotFound.into());
    }

    Ok(())
}

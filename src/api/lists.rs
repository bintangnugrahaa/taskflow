use leptos::{prelude::*, server_fn::codec::Json};
use uuid::Uuid;

use crate::models::ListDto;

#[cfg(feature = "ssr")]
mod ssr {
    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::server::{
        AppError,
        authz::{self, BoardAction},
        repo,
    };

    /// Resolves the board containing `list_id` and verifies `user_id` is authorized for `action`.
    pub async fn require_list_action(
        pool: &PgPool,
        user_id: Uuid,
        list_id: Uuid,
        action: BoardAction,
    ) -> Result<(), AppError> {
        let board_id = repo::lists::board_id_of(pool, list_id)
            .await?
            .ok_or(AppError::NotFound)?;
        authz::require_action(pool, user_id, board_id, action).await?;
        Ok(())
    }
}

/// Creates a new list on `board_id`; requires `"member"` or `"owner"` role.
#[server(prefix = "/api", endpoint = "lists/create", input = Json, output = Json)]
pub async fn create_list(
    board_id: Uuid,
    name: String,
    position: f64,
) -> Result<ListDto, ServerFnError> {
    use crate::server::{
        auth,
        authz::{self, BoardAction},
        repo,
        validation::{ListNameInput, validate_input, validate_position},
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_action(&pool, user.id, board_id, BoardAction::CreateList).await?;

    let input = ListNameInput::new(name);
    validate_input(&input)?;
    let position = validate_position(position)?;

    let list = repo::lists::create(&pool, board_id, &input.name, position).await?;
    Ok(list)
}

/// Renames an existing list; requires `"member"` or `"owner"` role on its board.
#[server(prefix = "/api", endpoint = "lists/rename", input = Json, output = Json)]
pub async fn rename_list(list_id: Uuid, name: String) -> Result<ListDto, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::BoardAction,
        repo,
        validation::{ListNameInput, validate_input},
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    ssr::require_list_action(&pool, user.id, list_id, BoardAction::RenameList).await?;

    let input = ListNameInput::new(name);
    validate_input(&input)?;

    let list = repo::lists::rename(&pool, list_id, &input.name)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(list)
}

/// Updates a list's `position`; requires `"member"` or `"owner"` role on its board.
#[server(prefix = "/api", endpoint = "lists/move", input = Json, output = Json)]
pub async fn move_list(list_id: Uuid, position: f64) -> Result<ListDto, ServerFnError> {
    use crate::server::{AppError, auth, authz::BoardAction, repo, validation::validate_position};

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    ssr::require_list_action(&pool, user.id, list_id, BoardAction::MoveList).await?;

    let position = validate_position(position)?;

    let list = repo::lists::move_to(&pool, list_id, position)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(list)
}

/// Permanently deletes a list and cascades to its cards and comments; restricted to the board owner.
#[server(prefix = "/api", endpoint = "lists/delete", input = Json, output = Json)]
pub async fn delete_list(list_id: Uuid) -> Result<(), ServerFnError> {
    use crate::server::{AppError, auth, authz::BoardAction, repo};

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    ssr::require_list_action(&pool, user.id, list_id, BoardAction::DeleteList).await?;

    if !repo::lists::delete(&pool, list_id).await? {
        return Err(AppError::NotFound.into());
    }

    Ok(())
}

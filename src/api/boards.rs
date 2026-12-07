use leptos::{prelude::*, server_fn::codec::Json};
use uuid::Uuid;

use crate::models::{BoardDetail, BoardSummary};

/// Lists all boards where the authenticated user is a member, ordered newest first.
#[server(prefix = "/api", endpoint = "boards/list", input = Json, output = Json)]
pub async fn list_boards() -> Result<Vec<BoardSummary>, ServerFnError> {
    use crate::server::{auth, repo};

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    let boards = repo::boards::list_for_user(&pool, user.id).await?;

    Ok(boards)
}

/// Creates a new board and assigns the creator as its `'owner'` in a single transaction.
#[server(prefix = "/api", endpoint = "boards/create", input = Json, output = Json)]
pub async fn create_board(
    name: String,
    #[server(default)] description: Option<String>,
) -> Result<BoardSummary, ServerFnError> {
    use crate::server::{
        auth, repo,
        validation::{BoardInput, validate_input},
    };

    let user = auth::current_user().await?;
    let input = BoardInput::new(name, description);
    validate_input(&input)?;

    let pool = super::pool_from_ctx()?;
    let board =
        repo::boards::create(&pool, user.id, &input.name, input.description.as_deref()).await?;

    Ok(board)
}

/// Fetches board metadata, current user's role, members, and ordered lists with their ordered cards.
#[server(prefix = "/api", endpoint = "boards/get", input = Json, output = Json)]
pub async fn get_board(board_id: Uuid) -> Result<BoardDetail, ServerFnError> {
    use std::collections::HashMap;

    use crate::{
        models::{BoardList, CardSummary},
        server::{
            AppError, auth,
            authz::{self, Role},
            repo,
        },
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    let role = authz::require_role(&pool, user.id, board_id, Role::Viewer).await?;

    let board = repo::boards::find_info(&pool, board_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let members = repo::members::list_by_board(&pool, board_id).await?;

    let mut cards_by_list: HashMap<Uuid, Vec<CardSummary>> = HashMap::new();
    for card in repo::cards::list_by_board(&pool, board_id).await? {
        cards_by_list.entry(card.list_id).or_default().push(card);
    }

    let lists = repo::lists::list_by_board(&pool, board_id)
        .await?
        .into_iter()
        .map(|list| BoardList {
            id: list.id,
            name: list.name,
            position: list.position,
            cards: cards_by_list.remove(&list.id).unwrap_or_default(),
        })
        .collect();

    Ok(BoardDetail {
        board,
        my_role: role.as_str().to_string(),
        members,
        lists,
    })
}

/// Updates a board's name and description; restricted to the board owner.
#[server(prefix = "/api", endpoint = "boards/update", input = Json, output = Json)]
pub async fn update_board(
    board_id: Uuid,
    name: String,
    #[server(default)] description: Option<String>,
) -> Result<BoardSummary, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, Role},
        repo,
        validation::{BoardInput, validate_input},
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_role(&pool, user.id, board_id, Role::Owner).await?;

    let input = BoardInput::new(name, description);
    validate_input(&input)?;

    let board = repo::boards::update(
        &pool,
        board_id,
        user.id,
        &input.name,
        input.description.as_deref(),
    )
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(board)
}

/// Permanently deletes a board and cascades to its members; restricted to the board owner.
#[server(prefix = "/api", endpoint = "boards/delete", input = Json, output = Json)]
pub async fn delete_board(board_id: Uuid) -> Result<(), ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, Role},
        repo,
    };

    let user = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_role(&pool, user.id, board_id, Role::Owner).await?;

    if !repo::boards::delete(&pool, board_id).await? {
        return Err(AppError::NotFound.into());
    }

    Ok(())
}

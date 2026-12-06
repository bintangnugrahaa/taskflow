use leptos::{prelude::*, server_fn::codec::Json};
use uuid::Uuid;

use crate::models::MemberDto;

#[cfg(feature = "ssr")]
mod ssr {
    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::server::{
        AppError,
        authz::{self, Role},
        repo,
    };

    /// Ensures `user_id` is an existing non-owner member of `board_id`.
    pub async fn require_manageable_member(
        pool: &PgPool,
        board_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), AppError> {
        let target_role_raw = repo::members::find_role(pool, board_id, user_id)
            .await?
            .ok_or(AppError::NotFound)?;
        let target_role = Role::parse(&target_role_raw).ok_or_else(|| {
            AppError::Internal(format!(
                "unexpected board_members.role value: {target_role_raw}"
            ))
        })?;
        if !authz::can_manage_member(target_role) {
            return Err(AppError::Forbidden);
        }
        Ok(())
    }
}

/// Adds an existing user to a board as `"member"` or `"viewer"`; restricted to the board owner.
#[server(prefix = "/api", endpoint = "members/add", input = Json, output = Json)]
pub async fn add_member(
    board_id: Uuid,
    email: String,
    role: String,
) -> Result<MemberDto, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, BoardAction},
        repo,
        validation::AddMemberInput,
    };

    let actor = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_action(&pool, actor.id, board_id, BoardAction::AddMember).await?;

    let (input, target_role) = AddMemberInput::parse(email, &role)?;
    let target_user = repo::users::find_by_email(&pool, &input.email)
        .await?
        .ok_or(AppError::UserNotFound)?;

    let member = repo::members::add(&pool, board_id, target_user.id, target_role.as_str()).await?;

    // TODO(T-052): notify target_user.id (added_to_board)
    Ok(member)
}

/// Changes a non-owner member's role to `"member"` or `"viewer"`, clearing board card assignees on downgrade to `"viewer"`.
#[server(prefix = "/api", endpoint = "members/set_role", input = Json, output = Json)]
pub async fn set_member_role(
    board_id: Uuid,
    user_id: Uuid,
    role: String,
) -> Result<MemberDto, ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, BoardAction},
        repo,
        validation::parse_grantable_member_role,
    };

    let actor = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_action(&pool, actor.id, board_id, BoardAction::SetMemberRole).await?;

    let target_role = parse_grantable_member_role(&role)?;
    ssr::require_manageable_member(&pool, board_id, user_id).await?;

    let member = repo::members::set_role(&pool, board_id, user_id, target_role.as_str())
        .await?
        .ok_or(AppError::NotFound)?;

    Ok(member)
}

/// Removes a non-owner member from a board and clears their card assignees on that board; restricted to the board owner.
#[server(prefix = "/api", endpoint = "members/remove", input = Json, output = Json)]
pub async fn remove_member(board_id: Uuid, user_id: Uuid) -> Result<(), ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, BoardAction},
        repo,
    };

    let actor = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_action(&pool, actor.id, board_id, BoardAction::RemoveMember).await?;

    ssr::require_manageable_member(&pool, board_id, user_id).await?;

    if !repo::members::remove(&pool, board_id, user_id).await? {
        return Err(AppError::NotFound.into());
    }

    Ok(())
}

/// Allows a `"member"` or `"viewer"` to leave a board, clearing their card assignees on that board; forbidden for the owner.
#[server(prefix = "/api", endpoint = "members/leave", input = Json, output = Json)]
pub async fn leave_board(board_id: Uuid) -> Result<(), ServerFnError> {
    use crate::server::{
        AppError, auth,
        authz::{self, BoardAction},
        repo,
    };

    let actor = auth::current_user().await?;
    let pool = super::pool_from_ctx()?;
    authz::require_action(&pool, actor.id, board_id, BoardAction::LeaveBoard).await?;

    if !repo::members::remove(&pool, board_id, actor.id).await? {
        return Err(AppError::NotFound.into());
    }

    Ok(())
}

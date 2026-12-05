#![cfg(feature = "ssr")]

use sqlx::PgPool;
use taskflow::server::{
    AppError,
    authz::{BoardAction, Role, require_action, require_role},
};
use uuid::Uuid;

async fn insert_user(pool: &PgPool, email: &str, name: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (email, name, password_hash) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(email)
    .bind(name)
    .bind("argon2-placeholder-hash")
    .fetch_one(pool)
    .await
}

async fn insert_board(pool: &PgPool, name: &str, created_by: Uuid) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO boards (name, created_by) VALUES ($1, $2) RETURNING id",
    )
    .bind(name)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

async fn insert_member(
    pool: &PgPool,
    board_id: Uuid,
    user_id: Uuid,
    role: Role,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO board_members (board_id, user_id, role) VALUES ($1, $2, $3)")
        .bind(board_id)
        .bind(user_id)
        .bind(role.as_str())
        .execute(pool)
        .await?;
    Ok(())
}

#[sqlx::test]
async fn require_role_enforces_hierarchy_and_hides_non_member_boards(
    pool: PgPool,
) -> sqlx::Result<()> {
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board_id = insert_board(&pool, "Board Alpha", owner).await?;
    insert_member(&pool, board_id, owner, Role::Owner).await?;
    insert_member(&pool, board_id, member, Role::Member).await?;
    insert_member(&pool, board_id, viewer, Role::Viewer).await?;

    let missing_board_id = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0001);

    for min in [Role::Viewer, Role::Member, Role::Owner] {
        assert_eq!(
            require_role(&pool, outsider, board_id, min).await,
            Err(AppError::NotFound),
            "non-member on existing board must receive NotFound for {min:?}"
        );
        assert_eq!(
            require_role(&pool, owner, missing_board_id, min).await,
            Err(AppError::NotFound),
            "missing board must also return NotFound for {min:?}"
        );
    }

    assert_eq!(
        require_role(&pool, viewer, board_id, Role::Viewer).await,
        Ok(Role::Viewer)
    );
    assert_eq!(
        require_role(&pool, viewer, board_id, Role::Member).await,
        Err(AppError::Forbidden)
    );
    assert_eq!(
        require_role(&pool, viewer, board_id, Role::Owner).await,
        Err(AppError::Forbidden)
    );

    assert_eq!(
        require_role(&pool, member, board_id, Role::Viewer).await,
        Ok(Role::Member)
    );
    assert_eq!(
        require_role(&pool, member, board_id, Role::Member).await,
        Ok(Role::Member)
    );
    assert_eq!(
        require_role(&pool, member, board_id, Role::Owner).await,
        Err(AppError::Forbidden)
    );

    for min in [Role::Viewer, Role::Member, Role::Owner] {
        assert_eq!(
            require_role(&pool, owner, board_id, min).await,
            Ok(Role::Owner)
        );
    }

    Ok(())
}

#[sqlx::test]
async fn require_action_enforces_special_and_threshold_rules(pool: PgPool) -> sqlx::Result<()> {
    let owner = insert_user(&pool, "owner2@example.com", "Owner").await?;
    let member = insert_user(&pool, "member2@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer2@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider2@example.com", "Outsider").await?;

    let board_a = insert_board(&pool, "Board A", owner).await?;
    let board_b = insert_board(&pool, "Board B", outsider).await?;
    insert_member(&pool, board_a, owner, Role::Owner).await?;
    insert_member(&pool, board_a, member, Role::Member).await?;
    insert_member(&pool, board_a, viewer, Role::Viewer).await?;
    insert_member(&pool, board_b, outsider, Role::Owner).await?;

    // Membership is scoped per board: being owner of Board B grants no access to Board A.
    assert_eq!(
        require_action(&pool, outsider, board_a, BoardAction::GetBoard).await,
        Err(AppError::NotFound)
    );

    // LeaveBoard allows Viewer and Member, but forbids Owner.
    assert_eq!(
        require_action(&pool, viewer, board_a, BoardAction::LeaveBoard).await,
        Ok(Role::Viewer)
    );
    assert_eq!(
        require_action(&pool, member, board_a, BoardAction::LeaveBoard).await,
        Ok(Role::Member)
    );
    assert_eq!(
        require_action(&pool, owner, board_a, BoardAction::LeaveBoard).await,
        Err(AppError::Forbidden)
    );

    // DeleteComment: Owner deletes any, Member deletes own only, Viewer is denied even if author.
    assert_eq!(
        require_action(
            &pool,
            owner,
            board_a,
            BoardAction::DeleteComment { is_author: false }
        )
        .await,
        Ok(Role::Owner)
    );
    assert_eq!(
        require_action(
            &pool,
            member,
            board_a,
            BoardAction::DeleteComment { is_author: true }
        )
        .await,
        Ok(Role::Member)
    );
    assert_eq!(
        require_action(
            &pool,
            member,
            board_a,
            BoardAction::DeleteComment { is_author: false }
        )
        .await,
        Err(AppError::Forbidden)
    );
    assert_eq!(
        require_action(
            &pool,
            viewer,
            board_a,
            BoardAction::DeleteComment { is_author: true }
        )
        .await,
        Err(AppError::Forbidden)
    );

    // Standard threshold samples across roles.
    assert_eq!(
        require_action(&pool, viewer, board_a, BoardAction::GetBoard).await,
        Ok(Role::Viewer)
    );
    assert_eq!(
        require_action(&pool, viewer, board_a, BoardAction::CreateList).await,
        Err(AppError::Forbidden)
    );
    assert_eq!(
        require_action(&pool, member, board_a, BoardAction::CreateList).await,
        Ok(Role::Member)
    );
    assert_eq!(
        require_action(&pool, member, board_a, BoardAction::DeleteList).await,
        Err(AppError::Forbidden)
    );
    assert_eq!(
        require_action(&pool, owner, board_a, BoardAction::DeleteList).await,
        Ok(Role::Owner)
    );

    Ok(())
}

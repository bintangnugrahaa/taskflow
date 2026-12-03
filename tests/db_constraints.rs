#![cfg(feature = "ssr")]

use sqlx::PgPool;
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

async fn insert_list(
    pool: &PgPool,
    board_id: Uuid,
    name: &str,
    position: f64,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO lists (board_id, name, position) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(board_id)
    .bind(name)
    .bind(position)
    .fetch_one(pool)
    .await
}

#[sqlx::test]
async fn one_owner_per_board_constraint_is_enforced(pool: PgPool) -> sqlx::Result<()> {
    let owner_a = insert_user(&pool, "owner-a@example.com", "Owner A").await?;
    let owner_b = insert_user(&pool, "owner-b@example.com", "Owner B").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let board_id = insert_board(&pool, "Proyek Alpha", owner_a).await?;

    for (user_id, role) in [(owner_a, "owner"), (member, "member"), (viewer, "viewer")] {
        sqlx::query("INSERT INTO board_members (board_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(board_id)
            .bind(user_id)
            .bind(role)
            .execute(&pool)
            .await?;
    }

    let err =
        sqlx::query("INSERT INTO board_members (board_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(board_id)
            .bind(owner_b)
            .bind("owner")
            .execute(&pool)
            .await
            .expect_err("second owner on the same board must be rejected");

    let db_err = err
        .as_database_error()
        .expect("expected PostgreSQL database error");
    assert!(db_err.is_unique_violation(), "unexpected error: {db_err}");
    assert_eq!(db_err.code().as_deref(), Some("23505"));
    assert_eq!(db_err.constraint(), Some("board_members_one_owner"));

    Ok(())
}

#[sqlx::test]
async fn composite_fk_prevents_card_from_moving_to_another_board_list(
    pool: PgPool,
) -> sqlx::Result<()> {
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let board_a = insert_board(&pool, "Board A", owner).await?;
    let board_b = insert_board(&pool, "Board B", owner).await?;
    let list_a1 = insert_list(&pool, board_a, "To Do", 1024.0).await?;
    let list_a2 = insert_list(&pool, board_a, "Doing", 2048.0).await?;
    let list_b = insert_list(&pool, board_b, "Board B List", 1024.0).await?;

    let insert_cross_board_err = sqlx::query(
        "INSERT INTO cards (board_id, list_id, title, position, created_by) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(board_a)
    .bind(list_b)
    .bind("Cross-board card")
    .bind(1024.0_f64)
    .bind(owner)
    .execute(&pool)
    .await
    .expect_err("inserting a card into a list from another board must be rejected");

    let db_err = insert_cross_board_err
        .as_database_error()
        .expect("expected PostgreSQL database error");
    assert!(
        db_err.is_foreign_key_violation(),
        "unexpected error: {db_err}"
    );
    assert_eq!(db_err.code().as_deref(), Some("23503"));
    assert_eq!(db_err.constraint(), Some("cards_list_board_fk"));

    let card_id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO cards (board_id, list_id, title, position, created_by) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(board_a)
    .bind(list_a1)
    .bind("Valid card")
    .bind(1024.0_f64)
    .bind(owner)
    .fetch_one(&pool)
    .await?;

    let move_cross_board_err = sqlx::query("UPDATE cards SET list_id = $1 WHERE id = $2")
        .bind(list_b)
        .bind(card_id)
        .execute(&pool)
        .await
        .expect_err("moving a card to a list on another board must be rejected");

    let db_err = move_cross_board_err
        .as_database_error()
        .expect("expected PostgreSQL database error");
    assert!(
        db_err.is_foreign_key_violation(),
        "unexpected error: {db_err}"
    );
    assert_eq!(db_err.code().as_deref(), Some("23503"));
    assert_eq!(db_err.constraint(), Some("cards_list_board_fk"));

    sqlx::query("UPDATE cards SET list_id = $1, position = $2 WHERE id = $3")
        .bind(list_a2)
        .bind(1024.0_f64)
        .bind(card_id)
        .execute(&pool)
        .await?;

    Ok(())
}

#[sqlx::test]
async fn non_lowercase_email_is_rejected(pool: PgPool) -> sqlx::Result<()> {
    for bad_email in ["MixedCase@Example.com", "ALLCAPS@EXAMPLE.COM"] {
        let err = insert_user(&pool, bad_email, "Test User")
            .await
            .expect_err("non-lowercase email must be rejected by check constraint");

        let db_err = err
            .as_database_error()
            .expect("expected PostgreSQL database error");
        assert!(db_err.is_check_violation(), "unexpected error: {db_err}");
        assert_eq!(db_err.code().as_deref(), Some("23514"));
        assert_eq!(db_err.constraint(), Some("users_email_lowercase"));
    }

    insert_user(&pool, "lowercase@example.com", "Valid User").await?;

    Ok(())
}

#![cfg(feature = "ssr")]

use axum::http::{Request, header::COOKIE, request::Parts};
use chrono::{DateTime, Utc};
use leptos::{
    prelude::{ServerFnError, provide_context},
    reactive::{computed::ScopedFuture, owner::Owner},
};
use leptos_axum::ResponseOptions;
use sqlx::PgPool;
use taskflow::{
    api::{
        boards::{create_board, get_board},
        lists::{
            CreateList, DeleteList, MoveList, RenameList, create_list, delete_list, move_list,
            rename_list,
        },
    },
    models::ListDto,
    server::{
        AppError, Config,
        auth::{SESSION_COOKIE_NAME, create_token},
        authz::Role,
        repo,
    },
};
use uuid::Uuid;

fn test_config() -> Config {
    Config {
        database_url: "postgres://taskflow:taskflow@localhost:5432/taskflow".to_string(),
        jwt_secret: "test-secret-key-with-at-least-32-characters".to_string(),
        jwt_ttl_hours: 168,
        cookie_secure: false,
    }
}

fn request_parts(cookie_header: Option<&str>) -> Parts {
    let mut builder = Request::builder();
    if let Some(cookie) = cookie_header {
        builder = builder.header(COOKIE, cookie);
    }
    builder
        .body(())
        .expect("empty test request should build")
        .into_parts()
        .0
}

fn session_cookie_for(user_id: Uuid, cfg: &Config) -> String {
    let token = create_token(user_id, cfg).expect("token creation should succeed");
    format!("{SESSION_COOKIE_NAME}={token}")
}

async fn run_with_user<F, Fut, T>(pool: PgPool, cfg: &Config, user_id: Option<Uuid>, f: F) -> T
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = T>,
{
    let cookie = user_id.map(|id| session_cookie_for(id, cfg));
    let parts = request_parts(cookie.as_deref());
    let response_options = ResponseOptions::default();
    let cfg_clone = cfg.clone();

    Owner::new()
        .with(|| {
            ScopedFuture::new(async move {
                provide_context(pool);
                provide_context(cfg_clone);
                provide_context(response_options);
                provide_context(parts);
                f().await
            })
        })
        .await
}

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

async fn insert_card(
    pool: &PgPool,
    board_id: Uuid,
    list_id: Uuid,
    title: &str,
    created_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO cards (board_id, list_id, title, position, created_by) \
         VALUES ($1, $2, $3, 1024.0, $4) RETURNING id",
    )
    .bind(board_id)
    .bind(list_id)
    .bind(title)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

async fn insert_comment(
    pool: &PgPool,
    card_id: Uuid,
    author_id: Uuid,
    body: &str,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO comments (card_id, author_id, body) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(card_id)
    .bind(author_id)
    .bind(body)
    .fetch_one(pool)
    .await
}

async fn list_state(pool: &PgPool, list_id: Uuid) -> sqlx::Result<(String, f64, DateTime<Utc>)> {
    sqlx::query_as::<_, (String, f64, DateTime<Utc>)>(
        "SELECT name, position, updated_at FROM lists WHERE id = $1",
    )
    .bind(list_id)
    .fetch_one(pool)
    .await
}

#[sqlx::test]
async fn lists_create_enforces_authz_and_validates_name_and_position(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board List".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    // API.md §3.4 request & response JSON shape check.
    let parsed_create: CreateList = serde_json::from_str(&format!(
        r#"{{"board_id":"{}","name":"To Do","position":1024.0}}"#,
        board.id
    ))
    .expect("CreateList JSON should deserialize");
    assert_eq!(parsed_create.board_id, board.id);
    assert_eq!(parsed_create.name, "To Do");
    assert_eq!(parsed_create.position, 1024.0);

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        create_list(board.id, "Anon".to_string(), 1024.0)
    })
    .await
    .expect_err("unauthenticated create_list must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Outsider and missing board -> NOT_FOUND (even with invalid inputs).
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        create_list(board.id, String::new(), f64::NAN)
    })
    .await
    .expect_err("outsider create_list must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let missing_board = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0301);
    let missing_board_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(missing_board, "Hilang".to_string(), 1024.0)
    })
    .await
    .expect_err("missing board create_list must return NOT_FOUND");
    assert!(matches!(
        missing_board_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Direct repo::lists::create on missing board maps FK violation to AppError::NotFound.
    assert_eq!(
        repo::lists::create(&pool, missing_board, "Direct Missing", 1024.0).await,
        Err(AppError::NotFound)
    );

    // Viewer -> FORBIDDEN (even with invalid inputs).
    let viewer_err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
        create_list(board.id, String::new(), f64::INFINITY)
    })
    .await
    .expect_err("viewer create_list must return FORBIDDEN");
    assert!(matches!(
        viewer_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    // Invalid names and non-finite positions -> VALIDATION.
    let too_long_name = "x".repeat(51);
    for (bad_name, bad_pos) in [
        ("", 1024.0),
        ("   \t\n  ", 1024.0),
        (too_long_name.as_str(), 1024.0),
        ("Valid", f64::NAN),
        ("Valid", f64::INFINITY),
        ("Valid", f64::NEG_INFINITY),
    ] {
        let err = run_with_user(pool.clone(), &cfg, Some(member), || {
            create_list(board.id, bad_name.to_string(), bad_pos)
        })
        .await
        .expect_err("invalid create_list input must fail validation");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    let count_before: i64 = sqlx::query_scalar("SELECT count(*) FROM lists")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count_before, 0);

    // Member and Owner can create lists (trimmed name, finite negative/zero/fractional positions).
    let member_list = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_list(board.id, "  To Do  ".to_string(), 1024.0)
    })
    .await
    .expect("member create_list should succeed");
    assert_eq!(member_list.board_id, board.id);
    assert_eq!(member_list.name, "To Do");
    assert_eq!(member_list.position, 1024.0);

    let list_json = serde_json::to_value(&member_list).expect("ListDto should serialize");
    assert_eq!(
        list_json,
        serde_json::json!({
            "id": member_list.id,
            "board_id": board.id,
            "name": "To Do",
            "position": 1024.0,
        })
    );

    let max_name = "é".repeat(50);
    let owner_list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, max_name.clone(), -1024.5)
    })
    .await
    .expect("owner create_list should succeed");
    assert_eq!(owner_list.board_id, board.id);
    assert_eq!(owner_list.name, max_name);
    assert_eq!(owner_list.position, -1024.5);

    Ok(())
}

#[sqlx::test]
async fn lists_rename_enforces_authz_validation_and_updates_timestamp(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Rename".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "Awal".to_string(), 1024.0)
    })
    .await
    .expect("create_list should succeed");

    let parsed_rename: RenameList =
        serde_json::from_str(&format!(r#"{{"list_id":"{}","name":"Baru"}}"#, list.id))
            .expect("RenameList JSON should deserialize");
    assert_eq!(parsed_rename.list_id, list.id);
    assert_eq!(parsed_rename.name, "Baru");

    let (_, _, initial_updated_at) = list_state(&pool, list.id).await?;

    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        rename_list(list.id, "Hack".to_string())
    })
    .await
    .expect_err("unauthenticated rename_list must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    let missing_list = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0302);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        rename_list(missing_list, "Tidak Ada".to_string())
    })
    .await
    .expect_err("missing list rename must return NOT_FOUND");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        rename_list(list.id, String::new())
    })
    .await
    .expect_err("outsider rename_list must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let viewer_err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
        rename_list(list.id, String::new())
    })
    .await
    .expect_err("viewer rename_list must return FORBIDDEN");
    assert!(matches!(
        viewer_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    for bad_name in [String::new(), "   ".to_string(), "r".repeat(51)] {
        let err = run_with_user(pool.clone(), &cfg, Some(member), || {
            rename_list(list.id, bad_name.clone())
        })
        .await
        .expect_err("invalid rename_list name must fail validation");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    let (name_before, pos_before, updated_before) = list_state(&pool, list.id).await?;
    assert_eq!(name_before, "Awal");
    assert_eq!(pos_before, 1024.0);
    assert_eq!(updated_before, initial_updated_at);

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    let renamed_by_member = run_with_user(pool.clone(), &cfg, Some(member), || {
        rename_list(list.id, "  Sedang Dikerjakan  ".to_string())
    })
    .await
    .expect("member rename_list should succeed");
    assert_eq!(
        renamed_by_member,
        ListDto {
            id: list.id,
            board_id: board.id,
            name: "Sedang Dikerjakan".to_string(),
            position: 1024.0,
        }
    );

    let (name_after_member, pos_after_member, updated_after_member) =
        list_state(&pool, list.id).await?;
    assert_eq!(name_after_member, "Sedang Dikerjakan");
    assert_eq!(pos_after_member, 1024.0);
    assert!(
        updated_after_member > initial_updated_at,
        "updated_at must advance on rename"
    );

    let renamed_by_owner = run_with_user(pool.clone(), &cfg, Some(owner), || {
        rename_list(list.id, "Selesai".to_string())
    })
    .await
    .expect("owner rename_list should succeed");
    assert_eq!(renamed_by_owner.name, "Selesai");

    Ok(())
}

#[sqlx::test]
async fn lists_move_enforces_authz_validation_and_updates_timestamp(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Move".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "To Do".to_string(), 1024.0)
    })
    .await
    .expect("create_list should succeed");

    let parsed_move: MoveList =
        serde_json::from_str(&format!(r#"{{"list_id":"{}","position":512.0}}"#, list.id))
            .expect("MoveList JSON should deserialize");
    assert_eq!(parsed_move.list_id, list.id);
    assert_eq!(parsed_move.position, 512.0);

    let (_, _, initial_updated_at) = list_state(&pool, list.id).await?;

    let anon_err = run_with_user(pool.clone(), &cfg, None, || move_list(list.id, 512.0))
        .await
        .expect_err("unauthenticated move_list must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    let missing_list = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0303);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        move_list(missing_list, 512.0)
    })
    .await
    .expect_err("missing list move must return NOT_FOUND");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        move_list(list.id, f64::NAN)
    })
    .await
    .expect_err("outsider move_list must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let viewer_err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
        move_list(list.id, f64::INFINITY)
    })
    .await
    .expect_err("viewer move_list must return FORBIDDEN");
    assert!(matches!(
        viewer_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    for bad_pos in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let err = run_with_user(pool.clone(), &cfg, Some(member), || {
            move_list(list.id, bad_pos)
        })
        .await
        .expect_err("non-finite move_list position must fail validation");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    let (name_before, pos_before, updated_before) = list_state(&pool, list.id).await?;
    assert_eq!(name_before, "To Do");
    assert_eq!(pos_before, 1024.0);
    assert_eq!(updated_before, initial_updated_at);

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    let moved_by_member = run_with_user(pool.clone(), &cfg, Some(member), || {
        move_list(list.id, 512.25)
    })
    .await
    .expect("member move_list should succeed");
    assert_eq!(
        moved_by_member,
        ListDto {
            id: list.id,
            board_id: board.id,
            name: "To Do".to_string(),
            position: 512.25,
        }
    );

    let (_, pos_after_member, updated_after_member) = list_state(&pool, list.id).await?;
    assert_eq!(pos_after_member, 512.25);
    assert!(
        updated_after_member > initial_updated_at,
        "updated_at must advance on move"
    );

    let moved_by_owner = run_with_user(pool.clone(), &cfg, Some(owner), || {
        move_list(list.id, -2048.0)
    })
    .await
    .expect("owner move_list should succeed");
    assert_eq!(moved_by_owner.position, -2048.0);

    Ok(())
}

#[sqlx::test]
async fn lists_delete_is_owner_only_and_cascades_to_cards_and_comments(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Delete List".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let list_a = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "Akan Dihapus".to_string(), 1024.0)
    })
    .await
    .expect("create_list A should succeed");
    let list_b = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "Tetap Ada".to_string(), 2048.0)
    })
    .await
    .expect("create_list B should succeed");

    let parsed_delete: DeleteList =
        serde_json::from_str(&format!(r#"{{"list_id":"{}"}}"#, list_a.id))
            .expect("DeleteList JSON should deserialize");
    assert_eq!(parsed_delete.list_id, list_a.id);

    let card_a = insert_card(&pool, board.id, list_a.id, "Card A", owner).await?;
    let card_b = insert_card(&pool, board.id, list_b.id, "Card B", member).await?;
    let _comment_a = insert_comment(&pool, card_a, member, "Komentar A").await?;
    let _comment_b = insert_comment(&pool, card_b, owner, "Komentar B").await?;

    let anon_err = run_with_user(pool.clone(), &cfg, None, || delete_list(list_a.id))
        .await
        .expect_err("unauthenticated delete_list must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    let missing_list = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0304);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        delete_list(missing_list)
    })
    .await
    .expect_err("missing list delete must return NOT_FOUND");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        delete_list(list_a.id)
    })
    .await
    .expect_err("outsider delete_list must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Both Viewer AND Member must be rejected with FORBIDDEN.
    for forbidden_actor in [viewer, member] {
        let err = run_with_user(pool.clone(), &cfg, Some(forbidden_actor), || {
            delete_list(list_a.id)
        })
        .await
        .expect_err("member/viewer delete_list must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    let lists_before: i64 = sqlx::query_scalar("SELECT count(*) FROM lists")
        .fetch_one(&pool)
        .await?;
    assert_eq!(lists_before, 2);

    // Owner deletes list_a -> cascades to card_a and comment_a while keeping list_b intact.
    run_with_user(pool.clone(), &cfg, Some(owner), || delete_list(list_a.id))
        .await
        .expect("owner delete_list should succeed");

    let list_a_count: i64 = sqlx::query_scalar("SELECT count(*) FROM lists WHERE id = $1")
        .bind(list_a.id)
        .fetch_one(&pool)
        .await?;
    let card_a_count: i64 = sqlx::query_scalar("SELECT count(*) FROM cards WHERE id = $1")
        .bind(card_a)
        .fetch_one(&pool)
        .await?;
    let comment_a_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM comments WHERE card_id = $1")
            .bind(card_a)
            .fetch_one(&pool)
            .await?;
    assert_eq!(list_a_count, 0);
    assert_eq!(card_a_count, 0);
    assert_eq!(comment_a_count, 0);

    let list_b_count: i64 = sqlx::query_scalar("SELECT count(*) FROM lists WHERE id = $1")
        .bind(list_b.id)
        .fetch_one(&pool)
        .await?;
    let card_b_count: i64 = sqlx::query_scalar("SELECT count(*) FROM cards WHERE id = $1")
        .bind(card_b)
        .fetch_one(&pool)
        .await?;
    let comment_b_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM comments WHERE card_id = $1")
            .bind(card_b)
            .fetch_one(&pool)
            .await?;
    assert_eq!(list_b_count, 1);
    assert_eq!(card_b_count, 1);
    assert_eq!(comment_b_count, 1);

    // Operations on the deleted list now return NOT_FOUND.
    for err in [
        run_with_user(pool.clone(), &cfg, Some(owner), || {
            rename_list(list_a.id, "Ghost".to_string())
        })
        .await
        .expect_err("rename after delete must fail")
        .to_string(),
        run_with_user(pool.clone(), &cfg, Some(owner), || {
            move_list(list_a.id, 1024.0)
        })
        .await
        .expect_err("move after delete must fail")
        .to_string(),
        run_with_user(pool, &cfg, Some(owner), || delete_list(list_a.id))
            .await
            .expect_err("double delete must fail")
            .to_string(),
    ] {
        assert!(err.contains("NOT_FOUND: "), "unexpected error: {err}");
    }

    Ok(())
}

#[sqlx::test]
async fn boards_get_returns_lists_ordered_by_position_asc(pool: PgPool) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;

    let board1 = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Utama".to_string(), None)
    })
    .await
    .expect("board1 creation should succeed");
    insert_member(&pool, board1.id, member, Role::Member).await?;
    insert_member(&pool, board1.id, viewer, Role::Viewer).await?;

    let board2 = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Lain".to_string(), None)
    })
    .await
    .expect("board2 creation should succeed");

    // Insert board2 list and out-of-order lists for board1.
    run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board2.id, "Milik Board Lain".to_string(), 100.0)
    })
    .await
    .expect("board2 list should succeed");

    let done = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board1.id, "Done".to_string(), 3072.0)
    })
    .await
    .expect("done list should succeed");
    let backlog = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_list(board1.id, "Backlog".to_string(), -1024.0)
    })
    .await
    .expect("backlog list should succeed");
    let todo = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_list(board1.id, "To Do".to_string(), 1024.0)
    })
    .await
    .expect("todo list should succeed");
    let doing = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board1.id, "Doing".to_string(), 2048.0)
    })
    .await
    .expect("doing list should succeed");
    let review = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_list(board1.id, "Review".to_string(), 2560.5)
    })
    .await
    .expect("review list should succeed");

    let card_in_todo = insert_card(&pool, board1.id, todo.id, "Card di To Do", owner).await?;

    for actor in [owner, member, viewer] {
        let detail = run_with_user(pool.clone(), &cfg, Some(actor), || get_board(board1.id))
            .await
            .expect("board member should read board detail with ordered lists");

        let summary: Vec<(Uuid, &str, f64)> = detail
            .lists
            .iter()
            .map(|l| (l.id, l.name.as_str(), l.position))
            .collect();
        assert_eq!(
            summary,
            vec![
                (backlog.id, "Backlog", -1024.0),
                (todo.id, "To Do", 1024.0),
                (doing.id, "Doing", 2048.0),
                (review.id, "Review", 2560.5),
                (done.id, "Done", 3072.0),
            ]
        );
        for list in &detail.lists {
            if list.id == todo.id {
                assert_eq!(list.cards.len(), 1);
                assert_eq!(list.cards[0].id, card_in_todo);
                assert_eq!(list.cards[0].title, "Card di To Do");
            } else {
                assert!(list.cards.is_empty());
            }
        }
    }

    // Reordering via move_list updates the order returned by boards/get.
    run_with_user(pool.clone(), &cfg, Some(member), || {
        move_list(done.id, 1536.0)
    })
    .await
    .expect("move_list should succeed");

    // Equal-position tie-breaker stays deterministic (created_at ASC, id ASC).
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let tie_first = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board1.id, "Tie 1".to_string(), 5000.0)
    })
    .await
    .expect("tie_first should succeed");
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let tie_second = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board1.id, "Tie 2".to_string(), 5000.0)
    })
    .await
    .expect("tie_second should succeed");

    let updated_detail = run_with_user(pool, &cfg, Some(viewer), || get_board(board1.id))
        .await
        .expect("viewer should see reordered lists");
    let updated_summary: Vec<(Uuid, &str, f64)> = updated_detail
        .lists
        .iter()
        .map(|l| (l.id, l.name.as_str(), l.position))
        .collect();
    assert_eq!(
        updated_summary,
        vec![
            (backlog.id, "Backlog", -1024.0),
            (todo.id, "To Do", 1024.0),
            (done.id, "Done", 1536.0),
            (doing.id, "Doing", 2048.0),
            (review.id, "Review", 2560.5),
            (tie_first.id, "Tie 1", 5000.0),
            (tie_second.id, "Tie 2", 5000.0),
        ]
    );

    Ok(())
}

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
    api::boards::{
        CreateBoard, UpdateBoard, create_board, delete_board, get_board, list_boards, update_board,
    },
    models::MemberDto,
    server::{
        Config,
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

#[sqlx::test]
async fn boards_create_assigns_creator_as_owner_and_is_atomic(pool: PgPool) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;

    // Unauthenticated create is rejected.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        create_board("Board Anon".to_string(), None)
    })
    .await
    .expect_err("unauthenticated create must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Omitted optional `description` in JSON body deserializes to None.
    let parsed_create: CreateBoard = serde_json::from_str(r#"{"name":"Board JSON"}"#)
        .expect("optional description should default");
    assert_eq!(parsed_create.name, "Board JSON");
    assert_eq!(parsed_create.description, None);

    // Invalid inputs return VALIDATION and do not create rows.
    let too_long_desc = "d".repeat(501);
    for (bad_name, bad_desc) in [
        ("", None),
        ("   ", None),
        (&"a".repeat(61), None),
        ("Valid", Some(too_long_desc.as_str())),
    ] {
        let err = run_with_user(pool.clone(), &cfg, Some(owner), || {
            create_board(bad_name.to_string(), bad_desc.map(str::to_string))
        })
        .await
        .expect_err("invalid board input must fail");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    let count_before: i64 = sqlx::query_scalar("SELECT count(*) FROM boards")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count_before, 0);

    // Valid create trims name/description and inserts creator as owner in one transaction.
    let created = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board(
            "  Proyek TaskFlow  ".to_string(),
            Some("  Papan utama  ".to_string()),
        )
    })
    .await
    .expect("create_board should succeed");

    assert_eq!(created.name, "Proyek TaskFlow");
    assert_eq!(created.description.as_deref(), Some("Papan utama"));
    assert_eq!(created.my_role, "owner");
    assert_eq!(created.member_count, 1);

    let db_role: Option<String> =
        sqlx::query_scalar("SELECT role FROM board_members WHERE board_id = $1 AND user_id = $2")
            .bind(created.id)
            .bind(owner)
            .fetch_optional(&pool)
            .await?;
    assert_eq!(db_role.as_deref(), Some("owner"));

    // Blank description normalizes to NULL.
    let created_blank_desc = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Tanpa Deskripsi".to_string(), Some("   \t\n ".to_string()))
    })
    .await
    .expect("create_board with blank description should succeed");
    assert_eq!(created_blank_desc.description, None);

    // Failing repo::boards::create with nonexistent user rolls back cleanly.
    let missing_user = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0099);
    repo::boards::create(&pool, missing_user, "Orphan", None)
        .await
        .expect_err("creating board for missing user must fail");
    let count_after: i64 = sqlx::query_scalar("SELECT count(*) FROM boards")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count_after, 2);

    Ok(())
}

#[sqlx::test]
async fn boards_list_returns_only_member_boards_newest_first(pool: PgPool) -> sqlx::Result<()> {
    let cfg = test_config();
    let alice = insert_user(&pool, "alice@example.com", "Alice").await?;
    let bob = insert_user(&pool, "bob@example.com", "Bob").await?;
    let carol = insert_user(&pool, "carol@example.com", "Carol").await?;

    let anon_err = run_with_user(pool.clone(), &cfg, None, list_boards)
        .await
        .expect_err("unauthenticated list must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    let board_a1 = run_with_user(pool.clone(), &cfg, Some(alice), || {
        create_board("Alice 1".to_string(), None)
    })
    .await
    .expect("alice board 1 should succeed");

    let board_bob_only = run_with_user(pool.clone(), &cfg, Some(bob), || {
        create_board("Bob Rahasia".to_string(), None)
    })
    .await
    .expect("bob private board should succeed");

    let board_shared = run_with_user(pool.clone(), &cfg, Some(bob), || {
        create_board("Shared".to_string(), Some("Kolaborasi".to_string()))
    })
    .await
    .expect("bob shared board should succeed");
    insert_member(&pool, board_shared.id, alice, Role::Viewer).await?;

    let board_a2 = run_with_user(pool.clone(), &cfg, Some(alice), || {
        create_board("Alice 2".to_string(), None)
    })
    .await
    .expect("alice board 2 should succeed");

    let alice_boards = run_with_user(pool.clone(), &cfg, Some(alice), list_boards)
        .await
        .expect("alice list_boards should succeed");
    let ids: Vec<Uuid> = alice_boards.iter().map(|b| b.id).collect();
    assert_eq!(ids, vec![board_a2.id, board_shared.id, board_a1.id]);
    assert!(!ids.contains(&board_bob_only.id));

    assert_eq!(alice_boards[0].my_role, "owner");
    assert_eq!(alice_boards[0].member_count, 1);
    assert_eq!(alice_boards[1].my_role, "viewer");
    assert_eq!(alice_boards[1].member_count, 2);

    let carol_boards = run_with_user(pool, &cfg, Some(carol), list_boards)
        .await
        .expect("carol list_boards should succeed");
    assert!(carol_boards.is_empty());

    Ok(())
}

#[sqlx::test]
async fn boards_get_enforces_membership_and_returns_members_with_empty_lists(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Detail".to_string(), Some("Catatan".to_string()))
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let anon_err = run_with_user(pool.clone(), &cfg, None, || get_board(board.id))
        .await
        .expect_err("unauthenticated get must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Non-member receives NOT_FOUND rather than FORBIDDEN.
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || get_board(board.id))
        .await
        .expect_err("non-member get must fail");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Non-existent board also returns NOT_FOUND.
    let missing_id = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0001);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || get_board(missing_id))
        .await
        .expect_err("missing board get must fail");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let expected_members = vec![
        MemberDto {
            user_id: owner,
            name: "Owner".to_string(),
            email: "owner@example.com".to_string(),
            role: "owner".to_string(),
        },
        MemberDto {
            user_id: member,
            name: "Member".to_string(),
            email: "member@example.com".to_string(),
            role: "member".to_string(),
        },
        MemberDto {
            user_id: viewer,
            name: "Viewer".to_string(),
            email: "viewer@example.com".to_string(),
            role: "viewer".to_string(),
        },
    ];

    for (actor, expected_role) in [(owner, "owner"), (member, "member"), (viewer, "viewer")] {
        let detail = run_with_user(pool.clone(), &cfg, Some(actor), || get_board(board.id))
            .await
            .expect("board member should read board detail");
        assert_eq!(detail.board.id, board.id);
        assert_eq!(detail.board.name, "Board Detail");
        assert_eq!(detail.board.description.as_deref(), Some("Catatan"));
        assert_eq!(detail.my_role, expected_role);
        assert_eq!(detail.members, expected_members);
        assert!(detail.lists.is_empty());
    }

    Ok(())
}

#[sqlx::test]
async fn boards_update_requires_owner_and_rejects_member_viewer_and_outsider(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Awal".to_string(), Some("Desc awal".to_string()))
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    // Optional description in UpdateBoard JSON defaults to None when omitted.
    let parsed_update: UpdateBoard =
        serde_json::from_str(&format!(r#"{{"board_id":"{}","name":"Baru"}}"#, board.id))
            .expect("optional description should default on update");
    assert_eq!(parsed_update.description, None);

    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        update_board(board.id, "Hack".to_string(), None)
    })
    .await
    .expect_err("unauthenticated update must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        update_board(board.id, "Hack".to_string(), None)
    })
    .await
    .expect_err("outsider update must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    for forbidden_actor in [member, viewer] {
        let err = run_with_user(pool.clone(), &cfg, Some(forbidden_actor), || {
            update_board(board.id, "Diubah Member".to_string(), None)
        })
        .await
        .expect_err("member/viewer update must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    let validation_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        update_board(board.id, "   ".to_string(), None)
    })
    .await
    .expect_err("blank name update must fail validation");
    assert!(matches!(
        validation_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
    ));

    // Confirm no unauthorized/invalid call modified the board.
    let (current_name, before_updated_at): (String, DateTime<Utc>) =
        sqlx::query_as("SELECT name, updated_at FROM boards WHERE id = $1")
            .bind(board.id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(current_name, "Awal");

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    let updated = run_with_user(pool.clone(), &cfg, Some(owner), || {
        update_board(
            board.id,
            "  Nama Baru  ".to_string(),
            Some("   ".to_string()),
        )
    })
    .await
    .expect("owner update should succeed");

    assert_eq!(updated.id, board.id);
    assert_eq!(updated.name, "Nama Baru");
    assert_eq!(updated.description, None);
    assert_eq!(updated.my_role, "owner");
    assert_eq!(updated.member_count, 3);

    let after_updated_at: DateTime<Utc> =
        sqlx::query_scalar("SELECT updated_at FROM boards WHERE id = $1")
            .bind(board.id)
            .fetch_one(&pool)
            .await?;
    assert!(
        after_updated_at > before_updated_at,
        "updated_at must advance on update"
    );

    Ok(())
}

#[sqlx::test]
async fn boards_delete_requires_owner_and_cascades_to_members(pool: PgPool) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Akan Dihapus".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let anon_err = run_with_user(pool.clone(), &cfg, None, || delete_board(board.id))
        .await
        .expect_err("unauthenticated delete must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        delete_board(board.id)
    })
    .await
    .expect_err("outsider delete must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    for forbidden_actor in [member, viewer] {
        let err = run_with_user(pool.clone(), &cfg, Some(forbidden_actor), || {
            delete_board(board.id)
        })
        .await
        .expect_err("member/viewer delete must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    // Board and all 3 members must still exist after rejected delete attempts.
    let members_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM board_members WHERE board_id = $1")
            .bind(board.id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(members_before, 3);

    // Owner deletes the board; cascade removes all board_members rows.
    run_with_user(pool.clone(), &cfg, Some(owner), || delete_board(board.id))
        .await
        .expect("owner delete should succeed");

    let boards_after: i64 = sqlx::query_scalar("SELECT count(*) FROM boards WHERE id = $1")
        .bind(board.id)
        .fetch_one(&pool)
        .await?;
    let members_after: i64 =
        sqlx::query_scalar("SELECT count(*) FROM board_members WHERE board_id = $1")
            .bind(board.id)
            .fetch_one(&pool)
            .await?;
    let users_after: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await?;
    assert_eq!(boards_after, 0);
    assert_eq!(members_after, 0);
    assert_eq!(users_after, 4);

    // Deleting or getting the deleted board now returns NOT_FOUND, and list_boards is empty.
    let get_after = run_with_user(pool.clone(), &cfg, Some(owner), || get_board(board.id))
        .await
        .expect_err("get_board after delete must return NOT_FOUND");
    assert!(matches!(
        get_after,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let delete_again = run_with_user(pool.clone(), &cfg, Some(owner), || delete_board(board.id))
        .await
        .expect_err("delete_board twice must return NOT_FOUND");
    assert!(matches!(
        delete_again,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let remaining = run_with_user(pool, &cfg, Some(owner), list_boards)
        .await
        .expect("list_boards after delete should succeed");
    assert!(remaining.is_empty());

    Ok(())
}

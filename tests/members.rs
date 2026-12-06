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
        members::{add_member, leave_board, remove_member, set_member_role},
    },
    server::{
        Config,
        auth::{SESSION_COOKIE_NAME, create_token},
        authz::Role,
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

async fn insert_card(
    pool: &PgPool,
    board_id: Uuid,
    list_id: Uuid,
    title: &str,
    assignee_id: Option<Uuid>,
    created_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO cards (board_id, list_id, title, position, assignee_id, created_by) \
         VALUES ($1, $2, $3, 1024.0, $4, $5) RETURNING id",
    )
    .bind(board_id)
    .bind(list_id)
    .bind(title)
    .bind(assignee_id)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

async fn card_assignee_and_updated_at(
    pool: &PgPool,
    card_id: Uuid,
) -> sqlx::Result<(Option<Uuid>, DateTime<Utc>)> {
    sqlx::query_as::<_, (Option<Uuid>, DateTime<Utc>)>(
        "SELECT assignee_id, updated_at FROM cards WHERE id = $1",
    )
    .bind(card_id)
    .fetch_one(pool)
    .await
}

#[sqlx::test]
async fn members_add_enforces_owner_authz_validation_lookup_and_conflict(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;
    let budi = insert_user(&pool, "budi@example.com", "Budi").await?;
    let sari = insert_user(&pool, "sari@example.com", "Sari").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Tim".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    // Unauthenticated caller -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        add_member(
            board.id,
            "budi@example.com".to_string(),
            "member".to_string(),
        )
    })
    .await
    .expect_err("unauthenticated add_member must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Outsider and missing board -> NOT_FOUND (never probes user emails).
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        add_member(
            board.id,
            "nobody@example.com".to_string(),
            "member".to_string(),
        )
    })
    .await
    .expect_err("outsider add_member must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let missing_board_id = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0010);
    let missing_board_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        add_member(
            missing_board_id,
            "budi@example.com".to_string(),
            "member".to_string(),
        )
    })
    .await
    .expect_err("missing board add_member must return NOT_FOUND");
    assert!(matches!(
        missing_board_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Member and Viewer -> FORBIDDEN.
    for forbidden_actor in [member, viewer] {
        let err = run_with_user(pool.clone(), &cfg, Some(forbidden_actor), || {
            add_member(
                board.id,
                "budi@example.com".to_string(),
                "member".to_string(),
            )
        })
        .await
        .expect_err("member/viewer add_member must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    // Invalid email or disallowed role ("owner", "admin", "") -> VALIDATION.
    for (bad_email, bad_role) in [
        ("bukan-email", "member"),
        ("", "viewer"),
        ("budi@example.com", "owner"),
        ("budi@example.com", "admin"),
        ("budi@example.com", ""),
        ("budi@example.com", "MEMBER"),
    ] {
        let err = run_with_user(pool.clone(), &cfg, Some(owner), || {
            add_member(board.id, bad_email.to_string(), bad_role.to_string())
        })
        .await
        .expect_err("invalid email/role must return VALIDATION");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    // Unregistered email -> NOT_FOUND: Pengguna tidak ditemukan.
    let missing_user_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        add_member(
            board.id,
            "takada@example.com".to_string(),
            "member".to_string(),
        )
    })
    .await
    .expect_err("unregistered email must return NOT_FOUND");
    assert_eq!(
        missing_user_err,
        ServerFnError::ServerError("NOT_FOUND: Pengguna tidak ditemukan".to_string())
    );

    // Owner adds Budi with untrimmed/uppercase email as member -> succeeds.
    let added_budi = run_with_user(pool.clone(), &cfg, Some(owner), || {
        add_member(
            board.id,
            "  BUDI@Example.COM  ".to_string(),
            "member".to_string(),
        )
    })
    .await
    .expect("owner adding registered user as member should succeed");
    assert_eq!(added_budi.user_id, budi);
    assert_eq!(added_budi.name, "Budi");
    assert_eq!(added_budi.email, "budi@example.com");
    assert_eq!(added_budi.role, "member");

    // Owner adds Sari as viewer -> succeeds.
    let added_sari = run_with_user(pool.clone(), &cfg, Some(owner), || {
        add_member(
            board.id,
            "sari@example.com".to_string(),
            "viewer".to_string(),
        )
    })
    .await
    .expect("owner adding registered user as viewer should succeed");
    assert_eq!(added_sari.user_id, sari);
    assert_eq!(added_sari.role, "viewer");

    // Adding an existing member (or owner) again -> CONFLICT.
    for existing_email in ["budi@example.com", "owner@example.com"] {
        let conflict_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
            add_member(board.id, existing_email.to_string(), "viewer".to_string())
        })
        .await
        .expect_err("adding duplicate board member must return CONFLICT");
        assert!(matches!(
            conflict_err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("CONFLICT: ")
        ));
    }

    Ok(())
}

#[sqlx::test]
async fn members_set_role_enforces_authz_owner_protection_and_resets_assignee_on_viewer(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board_a = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board A".to_string(), None)
    })
    .await
    .expect("board A should be created");
    let board_b = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board B".to_string(), None)
    })
    .await
    .expect("board B should be created");

    insert_member(&pool, board_a.id, member, Role::Member).await?;
    insert_member(&pool, board_a.id, viewer, Role::Viewer).await?;
    insert_member(&pool, board_b.id, member, Role::Member).await?;

    let list_a = insert_list(&pool, board_a.id, "To Do", 1024.0).await?;
    let list_b = insert_list(&pool, board_b.id, "To Do", 1024.0).await?;

    let card_a_member_1 =
        insert_card(&pool, board_a.id, list_a, "Tugas M1", Some(member), owner).await?;
    let card_a_member_2 =
        insert_card(&pool, board_a.id, list_a, "Tugas M2", Some(member), member).await?;
    let card_a_owner =
        insert_card(&pool, board_a.id, list_a, "Tugas Owner", Some(owner), owner).await?;
    let card_b_member = insert_card(
        &pool,
        board_b.id,
        list_b,
        "Tugas Board B",
        Some(member),
        owner,
    )
    .await?;

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        set_member_role(board_a.id, member, "viewer".to_string())
    })
    .await
    .expect_err("unauthenticated set_role must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Outsider -> NOT_FOUND.
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        set_member_role(board_a.id, member, "viewer".to_string())
    })
    .await
    .expect_err("outsider set_role must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Member and Viewer callers -> FORBIDDEN.
    for forbidden_actor in [member, viewer] {
        let err = run_with_user(pool.clone(), &cfg, Some(forbidden_actor), || {
            set_member_role(board_a.id, member, "viewer".to_string())
        })
        .await
        .expect_err("member/viewer set_role must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    // Disallowed target role ("owner", "admin", "") -> VALIDATION.
    for bad_role in ["owner", "admin", ""] {
        let err = run_with_user(pool.clone(), &cfg, Some(owner), || {
            set_member_role(board_a.id, member, bad_role.to_string())
        })
        .await
        .expect_err("invalid role in set_role must return VALIDATION");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    // Target user not in board -> NOT_FOUND.
    let non_member_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        set_member_role(board_a.id, outsider, "member".to_string())
    })
    .await
    .expect_err("setting role for non-member must return NOT_FOUND");
    assert!(matches!(
        non_member_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Owner cannot have their role changed -> FORBIDDEN.
    for role in ["member", "viewer"] {
        let owner_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
            set_member_role(board_a.id, owner, role.to_string())
        })
        .await
        .expect_err("changing owner role must return FORBIDDEN");
        assert!(matches!(
            owner_err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    // Setting member -> "member" preserves existing card assignees on Board A.
    let same_role = run_with_user(pool.clone(), &cfg, Some(owner), || {
        set_member_role(board_a.id, member, "member".to_string())
    })
    .await
    .expect("setting member -> member should succeed");
    assert_eq!(same_role.role, "member");
    assert_eq!(
        card_assignee_and_updated_at(&pool, card_a_member_1)
            .await?
            .0,
        Some(member)
    );

    // Promoting viewer -> "member" succeeds.
    let promoted = run_with_user(pool.clone(), &cfg, Some(owner), || {
        set_member_role(board_a.id, viewer, "member".to_string())
    })
    .await
    .expect("promoting viewer to member should succeed");
    assert_eq!(promoted.user_id, viewer);
    assert_eq!(promoted.role, "member");

    let (_, before_updated_at) = card_assignee_and_updated_at(&pool, card_a_member_1).await?;
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // Downgrading member -> "viewer" resets their card assignees on Board A only.
    let downgraded = run_with_user(pool.clone(), &cfg, Some(owner), || {
        set_member_role(board_a.id, member, "viewer".to_string())
    })
    .await
    .expect("downgrading member to viewer should succeed");
    assert_eq!(downgraded.user_id, member);
    assert_eq!(downgraded.role, "viewer");

    let (a1_assignee, a1_updated_at) = card_assignee_and_updated_at(&pool, card_a_member_1).await?;
    let (a2_assignee, _) = card_assignee_and_updated_at(&pool, card_a_member_2).await?;
    let (owner_assignee, _) = card_assignee_and_updated_at(&pool, card_a_owner).await?;
    let (b_assignee, _) = card_assignee_and_updated_at(&pool, card_b_member).await?;

    assert_eq!(a1_assignee, None);
    assert!(a1_updated_at > before_updated_at);
    assert_eq!(a2_assignee, None);
    assert_eq!(owner_assignee, Some(owner));
    assert_eq!(b_assignee, Some(member));

    Ok(())
}

#[sqlx::test]
async fn members_remove_enforces_authz_owner_protection_and_resets_assignee(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board_a = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board A".to_string(), None)
    })
    .await
    .expect("board A should be created");
    let board_b = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board B".to_string(), None)
    })
    .await
    .expect("board B should be created");

    insert_member(&pool, board_a.id, member, Role::Member).await?;
    insert_member(&pool, board_a.id, viewer, Role::Viewer).await?;
    insert_member(&pool, board_b.id, member, Role::Member).await?;

    let list_a = insert_list(&pool, board_a.id, "Doing", 1024.0).await?;
    let list_b = insert_list(&pool, board_b.id, "Doing", 1024.0).await?;

    let card_a_member = insert_card(
        &pool,
        board_a.id,
        list_a,
        "Card Member A",
        Some(member),
        owner,
    )
    .await?;
    let card_a_owner = insert_card(
        &pool,
        board_a.id,
        list_a,
        "Card Owner A",
        Some(owner),
        owner,
    )
    .await?;
    let card_b_member = insert_card(
        &pool,
        board_b.id,
        list_b,
        "Card Member B",
        Some(member),
        owner,
    )
    .await?;

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        remove_member(board_a.id, member)
    })
    .await
    .expect_err("unauthenticated remove_member must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Outsider -> NOT_FOUND.
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        remove_member(board_a.id, member)
    })
    .await
    .expect_err("outsider remove_member must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Member and Viewer -> FORBIDDEN.
    for forbidden_actor in [member, viewer] {
        let err = run_with_user(pool.clone(), &cfg, Some(forbidden_actor), || {
            remove_member(board_a.id, viewer)
        })
        .await
        .expect_err("member/viewer remove_member must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    // Target user not in board -> NOT_FOUND.
    let missing_member_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        remove_member(board_a.id, outsider)
    })
    .await
    .expect_err("removing non-member must return NOT_FOUND");
    assert!(matches!(
        missing_member_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Owner cannot be removed -> FORBIDDEN, and remains owner.
    let remove_owner_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        remove_member(board_a.id, owner)
    })
    .await
    .expect_err("removing owner must return FORBIDDEN");
    assert!(matches!(
        remove_owner_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    let (_, before_updated_at) = card_assignee_and_updated_at(&pool, card_a_member).await?;
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // Owner removes member -> deletes membership and clears assignees on Board A only.
    run_with_user(pool.clone(), &cfg, Some(owner), || {
        remove_member(board_a.id, member)
    })
    .await
    .expect("owner removing member should succeed");

    let (a_member_assignee, a_member_updated_at) =
        card_assignee_and_updated_at(&pool, card_a_member).await?;
    let (a_owner_assignee, _) = card_assignee_and_updated_at(&pool, card_a_owner).await?;
    let (b_member_assignee, _) = card_assignee_and_updated_at(&pool, card_b_member).await?;
    assert_eq!(a_member_assignee, None);
    assert!(a_member_updated_at > before_updated_at);
    assert_eq!(a_owner_assignee, Some(owner));
    assert_eq!(b_member_assignee, Some(member));

    // Removed member can no longer access Board A, and removing again returns NOT_FOUND.
    let removed_get = run_with_user(pool.clone(), &cfg, Some(member), || get_board(board_a.id))
        .await
        .expect_err("removed member get_board must return NOT_FOUND");
    assert!(matches!(
        removed_get,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let remove_again = run_with_user(pool.clone(), &cfg, Some(owner), || {
        remove_member(board_a.id, member)
    })
    .await
    .expect_err("removing already removed member must return NOT_FOUND");
    assert!(matches!(
        remove_again,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Owner removes viewer -> succeeds.
    run_with_user(pool.clone(), &cfg, Some(owner), || {
        remove_member(board_a.id, viewer)
    })
    .await
    .expect("owner removing viewer should succeed");

    let remaining_members: i64 =
        sqlx::query_scalar("SELECT count(*) FROM board_members WHERE board_id = $1")
            .bind(board_a.id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(remaining_members, 1);

    Ok(())
}

#[sqlx::test]
async fn members_leave_forbids_owner_and_resets_assignee_for_member_and_viewer(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board_a = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board A".to_string(), None)
    })
    .await
    .expect("board A should be created");
    let board_b = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board B".to_string(), None)
    })
    .await
    .expect("board B should be created");

    insert_member(&pool, board_a.id, member, Role::Member).await?;
    insert_member(&pool, board_a.id, viewer, Role::Viewer).await?;
    insert_member(&pool, board_b.id, member, Role::Member).await?;

    let list_a = insert_list(&pool, board_a.id, "To Do", 1024.0).await?;
    let list_b = insert_list(&pool, board_b.id, "To Do", 1024.0).await?;

    let card_a_member = insert_card(
        &pool,
        board_a.id,
        list_a,
        "Card Member A",
        Some(member),
        owner,
    )
    .await?;
    let card_a_owner = insert_card(
        &pool,
        board_a.id,
        list_a,
        "Card Owner A",
        Some(owner),
        owner,
    )
    .await?;
    let card_b_member = insert_card(
        &pool,
        board_b.id,
        list_b,
        "Card Member B",
        Some(member),
        owner,
    )
    .await?;

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || leave_board(board_a.id))
        .await
        .expect_err("unauthenticated leave_board must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Outsider -> NOT_FOUND.
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        leave_board(board_a.id)
    })
    .await
    .expect_err("outsider leave_board must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Owner cannot leave -> FORBIDDEN.
    let owner_err = run_with_user(pool.clone(), &cfg, Some(owner), || leave_board(board_a.id))
        .await
        .expect_err("owner leave_board must return FORBIDDEN");
    assert!(matches!(
        owner_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    // Viewer can leave -> succeeds.
    run_with_user(pool.clone(), &cfg, Some(viewer), || leave_board(board_a.id))
        .await
        .expect("viewer leave_board should succeed");

    let viewer_after = run_with_user(pool.clone(), &cfg, Some(viewer), || get_board(board_a.id))
        .await
        .expect_err("viewer after leaving must get NOT_FOUND");
    assert!(matches!(
        viewer_after,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let (_, before_updated_at) = card_assignee_and_updated_at(&pool, card_a_member).await?;
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // Member can leave -> deletes membership and clears assignees on Board A only.
    run_with_user(pool.clone(), &cfg, Some(member), || leave_board(board_a.id))
        .await
        .expect("member leave_board should succeed");

    let (a_member_assignee, a_member_updated_at) =
        card_assignee_and_updated_at(&pool, card_a_member).await?;
    let (a_owner_assignee, _) = card_assignee_and_updated_at(&pool, card_a_owner).await?;
    let (b_member_assignee, _) = card_assignee_and_updated_at(&pool, card_b_member).await?;
    assert_eq!(a_member_assignee, None);
    assert!(a_member_updated_at > before_updated_at);
    assert_eq!(a_owner_assignee, Some(owner));
    assert_eq!(b_member_assignee, Some(member));

    // Leaving again returns NOT_FOUND; owner remains the sole member of Board A.
    let leave_again = run_with_user(pool.clone(), &cfg, Some(member), || leave_board(board_a.id))
        .await
        .expect_err("leaving twice must return NOT_FOUND");
    assert!(matches!(
        leave_again,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    let detail = run_with_user(pool, &cfg, Some(owner), || get_board(board_a.id))
        .await
        .expect("owner should still access Board A");
    assert_eq!(detail.members.len(), 1);
    assert_eq!(detail.members[0].user_id, owner);

    Ok(())
}

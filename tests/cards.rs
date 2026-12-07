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
        cards::{
            AssignCard, CreateCard, DeleteCard, GetCard, MoveCard, UpdateCard, assign_card,
            create_card, delete_card, get_card, move_card, update_card,
        },
        lists::create_list,
    },
    models::{CardDetail, CardSummary, UserRef},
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

#[derive(Debug, sqlx::FromRow)]
struct CardDbRow {
    board_id: Uuid,
    list_id: Uuid,
    title: String,
    description: String,
    position: f64,
    assignee_id: Option<Uuid>,
    created_by: Uuid,
    updated_at: DateTime<Utc>,
}

async fn card_db_row(pool: &PgPool, card_id: Uuid) -> sqlx::Result<CardDbRow> {
    sqlx::query_as::<_, CardDbRow>(
        "SELECT board_id, list_id, title, description, position, assignee_id, created_by, updated_at \
         FROM cards WHERE id = $1",
    )
    .bind(card_id)
    .fetch_one(pool)
    .await
}

#[sqlx::test]
async fn cards_create_enforces_authz_derives_board_id_and_validates_inputs(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Card".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let other_board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Other Board".to_string(), None)
    })
    .await
    .expect("other_board should succeed");

    let list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "To Do".to_string(), 1024.0)
    })
    .await
    .expect("create_list should succeed");

    // API.md §3.5 CreateCard JSON shape check (note: no board_id field from client).
    let parsed_create: CreateCard = serde_json::from_str(&format!(
        r#"{{"list_id":"{}","title":"Buat login","position":1024.0}}"#,
        list.id
    ))
    .expect("CreateCard JSON should deserialize");
    assert_eq!(parsed_create.list_id, list.id);
    assert_eq!(parsed_create.title, "Buat login");
    assert_eq!(parsed_create.position, 1024.0);

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        create_card(list.id, "Anon".to_string(), 1024.0)
    })
    .await
    .expect_err("unauthenticated create_card must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Missing list -> NOT_FOUND.
    let missing_list = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0401);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(missing_list, "Hilang".to_string(), 1024.0)
    })
    .await
    .expect_err("missing list create_card must return NOT_FOUND");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Outsider -> NOT_FOUND (even with invalid inputs).
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        create_card(list.id, String::new(), f64::NAN)
    })
    .await
    .expect_err("outsider create_card must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Viewer -> FORBIDDEN (even with invalid inputs).
    let viewer_err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
        create_card(list.id, String::new(), f64::INFINITY)
    })
    .await
    .expect_err("viewer create_card must return FORBIDDEN");
    assert!(matches!(
        viewer_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    // Invalid titles and non-finite positions -> VALIDATION.
    let too_long_title = "x".repeat(121);
    for (bad_title, bad_pos) in [
        ("", 1024.0),
        ("   \t\n  ", 1024.0),
        (too_long_title.as_str(), 1024.0),
        ("Valid", f64::NAN),
        ("Valid", f64::INFINITY),
        ("Valid", f64::NEG_INFINITY),
    ] {
        let err = run_with_user(pool.clone(), &cfg, Some(member), || {
            create_card(list.id, bad_title.to_string(), bad_pos)
        })
        .await
        .expect_err("invalid create_card input must fail validation");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    let count_before: i64 = sqlx::query_scalar("SELECT count(*) FROM cards")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count_before, 0);

    // Direct repo::cards::create with mismatched board_id is rejected by composite FK.
    repo::cards::create(&pool, other_board.id, list.id, owner, "Mismatch", 1024.0)
        .await
        .expect_err("mismatched board_id and list_id must be rejected by composite FK");

    // Member and Owner can create cards; board_id is derived from list.board_id.
    let member_card = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list.id, "  Buat login  ".to_string(), 1024.0)
    })
    .await
    .expect("member create_card should succeed");
    assert_eq!(
        member_card,
        CardSummary {
            id: member_card.id,
            list_id: list.id,
            title: "Buat login".to_string(),
            position: 1024.0,
            assignee: None,
            comment_count: 0,
        }
    );

    let summary_json = serde_json::to_value(&member_card).expect("CardSummary should serialize");
    assert_eq!(
        summary_json,
        serde_json::json!({
            "id": member_card.id,
            "list_id": list.id,
            "title": "Buat login",
            "position": 1024.0,
            "assignee": null,
            "comment_count": 0,
        })
    );

    let member_row = card_db_row(&pool, member_card.id).await?;
    assert_eq!(member_row.board_id, board.id);
    assert_eq!(member_row.list_id, list.id);
    assert_eq!(member_row.description, "");
    assert_eq!(member_row.created_by, member);
    assert_eq!(member_row.assignee_id, None);

    let max_title = "é".repeat(120);
    let owner_card = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(list.id, max_title.clone(), -512.25)
    })
    .await
    .expect("owner create_card should succeed");
    assert_eq!(owner_card.title, max_title);
    assert_eq!(owner_card.position, -512.25);

    Ok(())
}

#[sqlx::test]
async fn cards_get_and_update_enforce_authz_validation_and_detail_shape(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Detail Card".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "Doing".to_string(), 1024.0)
    })
    .await
    .expect("create_list should succeed");

    let created = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list.id, "Judul Awal".to_string(), 1024.0)
    })
    .await
    .expect("create_card should succeed");

    let parsed_get: GetCard = serde_json::from_str(&format!(r#"{{"card_id":"{}"}}"#, created.id))
        .expect("GetCard JSON should deserialize");
    assert_eq!(parsed_get.card_id, created.id);

    let parsed_update: UpdateCard = serde_json::from_str(&format!(
        r#"{{"card_id":"{}","title":"Judul Baru","description":"Catatan"}}"#,
        created.id
    ))
    .expect("UpdateCard JSON should deserialize");
    assert_eq!(parsed_update.card_id, created.id);
    assert_eq!(parsed_update.title, "Judul Baru");
    assert_eq!(parsed_update.description, "Catatan");

    // Even if a comment exists in DB, T-031 cards/get returns comments: [] until T-040.
    insert_comment(&pool, created.id, owner, "Komentar T-040 nanti").await?;

    // Unauthenticated -> UNAUTHENTICATED.
    for err in [
        run_with_user(pool.clone(), &cfg, None, || get_card(created.id))
            .await
            .expect_err("unauthenticated get_card must fail"),
        run_with_user(pool.clone(), &cfg, None, || {
            update_card(created.id, "X".to_string(), String::new())
        })
        .await
        .expect_err("unauthenticated update_card must fail"),
    ] {
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
        ));
    }

    // Missing card and outsider -> NOT_FOUND.
    let missing_card = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0402);
    for err in [
        run_with_user(pool.clone(), &cfg, Some(owner), || get_card(missing_card))
            .await
            .expect_err("missing get_card must fail"),
        run_with_user(pool.clone(), &cfg, Some(owner), || {
            update_card(missing_card, "X".to_string(), String::new())
        })
        .await
        .expect_err("missing update_card must fail"),
        run_with_user(pool.clone(), &cfg, Some(outsider), || get_card(created.id))
            .await
            .expect_err("outsider get_card must fail"),
        run_with_user(pool.clone(), &cfg, Some(outsider), || {
            update_card(created.id, String::new(), String::new())
        })
        .await
        .expect_err("outsider update_card must fail"),
    ] {
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
        ));
    }

    // Viewer CAN read card detail, CANNOT update card.
    let viewer_detail = run_with_user(pool.clone(), &cfg, Some(viewer), || get_card(created.id))
        .await
        .expect("viewer get_card should succeed");
    assert_eq!(viewer_detail.id, created.id);
    assert_eq!(viewer_detail.board_id, board.id);
    assert_eq!(viewer_detail.list_id, list.id);
    assert_eq!(viewer_detail.title, "Judul Awal");
    assert_eq!(viewer_detail.description, "");
    assert_eq!(viewer_detail.position, 1024.0);
    assert_eq!(viewer_detail.assignee, None);
    assert_eq!(
        viewer_detail.created_by,
        UserRef {
            id: member,
            name: "Member".to_string()
        }
    );
    assert!(viewer_detail.comments.is_empty());

    let viewer_update_err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
        update_card(created.id, String::new(), "d".repeat(5001))
    })
    .await
    .expect_err("viewer update_card must return FORBIDDEN");
    assert!(matches!(
        viewer_update_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    // Invalid update_card inputs -> VALIDATION without modifying DB.
    for (bad_title, bad_desc) in [
        (String::new(), "ok".to_string()),
        ("   ".to_string(), "ok".to_string()),
        ("t".repeat(121), "ok".to_string()),
        ("Valid".to_string(), "d".repeat(5001)),
    ] {
        let err = run_with_user(pool.clone(), &cfg, Some(member), || {
            update_card(created.id, bad_title.clone(), bad_desc.clone())
        })
        .await
        .expect_err("invalid update_card must fail validation");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    let initial_row = card_db_row(&pool, created.id).await?;
    assert_eq!(initial_row.title, "Judul Awal");
    assert_eq!(initial_row.description, "");

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // Member updates title and description -> returns CardDetail and advances updated_at.
    let updated_by_member: CardDetail = run_with_user(pool.clone(), &cfg, Some(member), || {
        update_card(
            created.id,
            "  Judul Diperbarui  ".to_string(),
            "  Baris 1\nBaris 2  ".to_string(),
        )
    })
    .await
    .expect("member update_card should succeed");

    assert_eq!(updated_by_member.id, created.id);
    assert_eq!(updated_by_member.board_id, board.id);
    assert_eq!(updated_by_member.list_id, list.id);
    assert_eq!(updated_by_member.title, "Judul Diperbarui");
    assert_eq!(updated_by_member.description, "Baris 1\nBaris 2");
    assert_eq!(updated_by_member.created_by.id, member);
    assert!(updated_by_member.updated_at > initial_row.updated_at);
    assert!(updated_by_member.comments.is_empty());

    // Owner can also update and clear description to "".
    let max_desc = "é".repeat(5000);
    let updated_by_owner = run_with_user(pool.clone(), &cfg, Some(owner), || {
        update_card(created.id, "Final".to_string(), max_desc.clone())
    })
    .await
    .expect("owner update_card with 5000 chars should succeed");
    assert_eq!(updated_by_owner.description, max_desc);

    let cleared = run_with_user(pool.clone(), &cfg, Some(owner), || {
        update_card(created.id, "Final".to_string(), "   ".to_string())
    })
    .await
    .expect("owner update_card clearing description should succeed");
    assert_eq!(cleared.description, "");

    // CardDetail JSON keys match API.md §2.
    let detail_json = serde_json::to_value(&cleared).expect("CardDetail should serialize");
    assert_eq!(
        detail_json,
        serde_json::json!({
            "id": created.id,
            "board_id": board.id,
            "list_id": list.id,
            "title": "Final",
            "description": "",
            "position": 1024.0,
            "assignee": null,
            "created_by": { "id": member, "name": "Member" },
            "created_at": cleared.created_at,
            "updated_at": cleared.updated_at,
            "comments": [],
        })
    );

    Ok(())
}

#[sqlx::test]
async fn cards_move_rejects_cross_board_list_enforces_authz_and_db_composite_fk(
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
    .expect("board_a should succeed");
    insert_member(&pool, board_a.id, member, Role::Member).await?;
    insert_member(&pool, board_a.id, viewer, Role::Viewer).await?;

    let board_b = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board B".to_string(), None)
    })
    .await
    .expect("board_b should succeed");

    let list_a1 = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board_a.id, "To Do".to_string(), 1024.0)
    })
    .await
    .expect("list_a1 should succeed");
    let list_a2 = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board_a.id, "Doing".to_string(), 2048.0)
    })
    .await
    .expect("list_a2 should succeed");
    let list_b = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board_b.id, "Board B List".to_string(), 1024.0)
    })
    .await
    .expect("list_b should succeed");

    let card = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list_a1.id, "Kartu Uji".to_string(), 1024.0)
    })
    .await
    .expect("create_card should succeed");

    let parsed_move: MoveCard = serde_json::from_str(&format!(
        r#"{{"card_id":"{}","list_id":"{}","position":512.0}}"#,
        card.id, list_a2.id
    ))
    .expect("MoveCard JSON should deserialize");
    assert_eq!(parsed_move.card_id, card.id);
    assert_eq!(parsed_move.list_id, list_a2.id);
    assert_eq!(parsed_move.position, 512.0);

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        move_card(card.id, list_a2.id, 512.0)
    })
    .await
    .expect_err("unauthenticated move_card must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Missing card -> NOT_FOUND.
    let missing_card = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0403);
    let missing_card_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        move_card(missing_card, list_a2.id, 512.0)
    })
    .await
    .expect_err("missing card move_card must return NOT_FOUND");
    assert!(matches!(
        missing_card_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Outsider -> NOT_FOUND (even with invalid position or cross-board list).
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        move_card(card.id, list_b.id, f64::NAN)
    })
    .await
    .expect_err("outsider move_card must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Viewer -> FORBIDDEN (even with cross-board list or invalid position).
    let viewer_err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
        move_card(card.id, list_b.id, f64::INFINITY)
    })
    .await
    .expect_err("viewer move_card must return FORBIDDEN");
    assert!(matches!(
        viewer_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    // Non-finite position -> VALIDATION.
    for bad_pos in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let err = run_with_user(pool.clone(), &cfg, Some(member), || {
            move_card(card.id, list_a2.id, bad_pos)
        })
        .await
        .expect_err("non-finite position must fail validation");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    // Missing target list -> NOT_FOUND.
    let missing_list = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0404);
    let missing_list_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        move_card(card.id, missing_list, 512.0)
    })
    .await
    .expect_err("missing target list must return NOT_FOUND");
    assert!(matches!(
        missing_list_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Moving to a list on another board -> VALIDATION (for both Owner of both boards and Member of Board A only).
    for actor in [owner, member] {
        let cross_err = run_with_user(pool.clone(), &cfg, Some(actor), || {
            move_card(card.id, list_b.id, 512.0)
        })
        .await
        .expect_err("cross-board move_card must return VALIDATION");
        assert!(matches!(
            cross_err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
        ));
    }

    // DB composite FK `cards_list_board_fk` also prevents cross-board moves at the DB layer.
    repo::cards::move_to(&pool, card.id, list_b.id, 512.0)
        .await
        .expect_err("direct repo::cards::move_to across boards must be rejected by composite FK");

    let before = card_db_row(&pool, card.id).await?;
    assert_eq!(before.board_id, board_a.id);
    assert_eq!(before.list_id, list_a1.id);
    assert_eq!(before.position, 1024.0);

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // Member moves card to list_a2 on the same board.
    let moved_by_member = run_with_user(pool.clone(), &cfg, Some(member), || {
        move_card(card.id, list_a2.id, 512.5)
    })
    .await
    .expect("member move_card within same board should succeed");
    assert_eq!(moved_by_member.list_id, list_a2.id);
    assert_eq!(moved_by_member.position, 512.5);

    let after_member = card_db_row(&pool, card.id).await?;
    assert_eq!(after_member.board_id, board_a.id);
    assert_eq!(after_member.list_id, list_a2.id);
    assert_eq!(after_member.position, 512.5);
    assert!(after_member.updated_at > before.updated_at);

    // Owner moves card within the same list (reorder).
    let moved_by_owner = run_with_user(pool.clone(), &cfg, Some(owner), || {
        move_card(card.id, list_a2.id, 2048.0)
    })
    .await
    .expect("owner move_card within same list should succeed");
    assert_eq!(moved_by_owner.list_id, list_a2.id);
    assert_eq!(moved_by_owner.position, 2048.0);

    Ok(())
}

#[sqlx::test]
async fn cards_assign_allows_owner_or_member_rejects_viewer_and_unassigns_without_notifications(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Assign".to_string(), None)
    })
    .await
    .expect("create_board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    // Outsider owns a separate board to confirm assign_card checks membership on this board.
    let _other_board = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        create_board("Board Outsider".to_string(), None)
    })
    .await
    .expect("other_board should succeed");

    let list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "To Do".to_string(), 1024.0)
    })
    .await
    .expect("create_list should succeed");

    let card = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(list.id, "Assign Task".to_string(), 1024.0)
    })
    .await
    .expect("create_card should succeed");

    let parsed_assign: AssignCard = serde_json::from_str(&format!(
        r#"{{"card_id":"{}","assignee_id":"{}"}}"#,
        card.id, member
    ))
    .expect("AssignCard JSON with UUID should deserialize");
    assert_eq!(parsed_assign.card_id, card.id);
    assert_eq!(parsed_assign.assignee_id, Some(member));

    let parsed_unassign: AssignCard = serde_json::from_str(&format!(
        r#"{{"card_id":"{}","assignee_id":null}}"#,
        card.id
    ))
    .expect("AssignCard JSON with null should deserialize");
    assert_eq!(parsed_unassign.assignee_id, None);

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || {
        assign_card(card.id, Some(member))
    })
    .await
    .expect_err("unauthenticated assign_card must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Missing card -> NOT_FOUND.
    let missing_card = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0405);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        assign_card(missing_card, Some(member))
    })
    .await
    .expect_err("missing card assign_card must return NOT_FOUND");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Outsider -> NOT_FOUND.
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        assign_card(card.id, Some(member))
    })
    .await
    .expect_err("outsider assign_card must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Viewer caller -> FORBIDDEN (for both assign and unassign).
    for target in [Some(member), None] {
        let err = run_with_user(pool.clone(), &cfg, Some(viewer), || {
            assign_card(card.id, target)
        })
        .await
        .expect_err("viewer assign_card must return FORBIDDEN");
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
        ));
    }

    // Assigning to board Viewer, board outsider, or nonexistent user -> VALIDATION.
    let missing_user = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0406);
    for invalid_assignee in [viewer, outsider, missing_user] {
        for actor in [owner, member] {
            let err = run_with_user(pool.clone(), &cfg, Some(actor), || {
                assign_card(card.id, Some(invalid_assignee))
            })
            .await
            .expect_err("assigning to viewer/non-member must be rejected");
            assert!(matches!(
                err,
                ServerFnError::ServerError(ref msg) if msg.starts_with("VALIDATION: ")
            ));
        }
    }
    assert_eq!(card_db_row(&pool, card.id).await?.assignee_id, None);

    let initial_updated_at = card_db_row(&pool, card.id).await?.updated_at;
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    // Member assigns card to Member -> succeeds.
    let assigned_member = run_with_user(pool.clone(), &cfg, Some(member), || {
        assign_card(card.id, Some(member))
    })
    .await
    .expect("member assign_card to member should succeed");
    assert_eq!(
        assigned_member.assignee,
        Some(UserRef {
            id: member,
            name: "Member".to_string(),
        })
    );
    let after_member_row = card_db_row(&pool, card.id).await?;
    assert_eq!(after_member_row.assignee_id, Some(member));
    assert!(after_member_row.updated_at > initial_updated_at);

    // Member assigns card to Owner -> succeeds.
    let assigned_owner = run_with_user(pool.clone(), &cfg, Some(member), || {
        assign_card(card.id, Some(owner))
    })
    .await
    .expect("member assign_card to owner should succeed");
    assert_eq!(
        assigned_owner.assignee,
        Some(UserRef {
            id: owner,
            name: "Owner".to_string(),
        })
    );
    assert_eq!(card_db_row(&pool, card.id).await?.assignee_id, Some(owner));

    // Owner unassigns card (`None`) -> clears assignee_id.
    let unassigned = run_with_user(pool.clone(), &cfg, Some(owner), || {
        assign_card(card.id, None)
    })
    .await
    .expect("owner assign_card(None) should unassign");
    assert_eq!(unassigned.assignee, None);
    assert_eq!(card_db_row(&pool, card.id).await?.assignee_id, None);

    // T-031 must NOT emit notifications yet (deferred to T-052).
    let notif_count: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications")
        .fetch_one(&pool)
        .await?;
    assert_eq!(notif_count, 0);

    Ok(())
}

#[sqlx::test]
async fn cards_delete_enforces_authz_and_cascades_comments(pool: PgPool) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;
    let outsider = insert_user(&pool, "outsider@example.com", "Outsider").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Delete Card".to_string(), None)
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

    let card_a = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(list.id, "Card A".to_string(), 1024.0)
    })
    .await
    .expect("card_a should succeed");
    let card_b = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list.id, "Card B".to_string(), 2048.0)
    })
    .await
    .expect("card_b should succeed");

    insert_comment(&pool, card_a.id, owner, "Komentar A").await?;
    insert_comment(&pool, card_b.id, member, "Komentar B").await?;

    let parsed_delete: DeleteCard =
        serde_json::from_str(&format!(r#"{{"card_id":"{}"}}"#, card_a.id))
            .expect("DeleteCard JSON should deserialize");
    assert_eq!(parsed_delete.card_id, card_a.id);

    // Unauthenticated -> UNAUTHENTICATED.
    let anon_err = run_with_user(pool.clone(), &cfg, None, || delete_card(card_a.id))
        .await
        .expect_err("unauthenticated delete_card must fail");
    assert!(matches!(
        anon_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("UNAUTHENTICATED: ")
    ));

    // Missing card -> NOT_FOUND.
    let missing_card = Uuid::from_u128(0xdead_beef_0000_0000_0000_0000_0000_0407);
    let missing_err = run_with_user(pool.clone(), &cfg, Some(owner), || {
        delete_card(missing_card)
    })
    .await
    .expect_err("missing delete_card must return NOT_FOUND");
    assert!(matches!(
        missing_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Outsider -> NOT_FOUND.
    let outsider_err = run_with_user(pool.clone(), &cfg, Some(outsider), || {
        delete_card(card_a.id)
    })
    .await
    .expect_err("outsider delete_card must return NOT_FOUND");
    assert!(matches!(
        outsider_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
    ));

    // Viewer -> FORBIDDEN.
    let viewer_err = run_with_user(pool.clone(), &cfg, Some(viewer), || delete_card(card_a.id))
        .await
        .expect_err("viewer delete_card must return FORBIDDEN");
    assert!(matches!(
        viewer_err,
        ServerFnError::ServerError(ref msg) if msg.starts_with("FORBIDDEN: ")
    ));

    // Member deletes card_a (created by Owner) -> succeeds and cascades comments on card_a.
    run_with_user(pool.clone(), &cfg, Some(member), || delete_card(card_a.id))
        .await
        .expect("member delete_card should succeed");

    let card_a_count: i64 = sqlx::query_scalar("SELECT count(*) FROM cards WHERE id = $1")
        .bind(card_a.id)
        .fetch_one(&pool)
        .await?;
    let comment_a_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM comments WHERE card_id = $1")
            .bind(card_a.id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(card_a_count, 0);
    assert_eq!(comment_a_count, 0);

    // card_b and its comment remain intact until Owner deletes card_b.
    let card_b_count: i64 = sqlx::query_scalar("SELECT count(*) FROM cards WHERE id = $1")
        .bind(card_b.id)
        .fetch_one(&pool)
        .await?;
    let comment_b_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM comments WHERE card_id = $1")
            .bind(card_b.id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(card_b_count, 1);
    assert_eq!(comment_b_count, 1);

    // Subsequent operations on deleted card_a return NOT_FOUND.
    for err in [
        run_with_user(pool.clone(), &cfg, Some(owner), || get_card(card_a.id))
            .await
            .expect_err("get_card after delete must fail"),
        run_with_user(pool.clone(), &cfg, Some(owner), || {
            update_card(card_a.id, "Ghost".to_string(), String::new())
        })
        .await
        .expect_err("update_card after delete must fail"),
        run_with_user(pool.clone(), &cfg, Some(owner), || {
            move_card(card_a.id, list.id, 1024.0)
        })
        .await
        .expect_err("move_card after delete must fail"),
        run_with_user(pool.clone(), &cfg, Some(owner), || {
            assign_card(card_a.id, Some(member))
        })
        .await
        .expect_err("assign_card after delete must fail"),
        run_with_user(pool.clone(), &cfg, Some(owner), || delete_card(card_a.id))
            .await
            .expect_err("double delete_card must fail"),
    ] {
        assert!(matches!(
            err,
            ServerFnError::ServerError(ref msg) if msg.starts_with("NOT_FOUND: ")
        ));
    }

    // Owner deletes card_b -> succeeds.
    run_with_user(pool, &cfg, Some(owner), || delete_card(card_b.id))
        .await
        .expect("owner delete_card should succeed");

    Ok(())
}

#[sqlx::test]
async fn boards_get_populates_ordered_cards_per_list_with_zero_comment_count(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();
    let owner = insert_user(&pool, "owner@example.com", "Owner").await?;
    let member = insert_user(&pool, "member@example.com", "Member").await?;
    let viewer = insert_user(&pool, "viewer@example.com", "Viewer").await?;

    let board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Cards".to_string(), None)
    })
    .await
    .expect("board should succeed");
    insert_member(&pool, board.id, member, Role::Member).await?;
    insert_member(&pool, board.id, viewer, Role::Viewer).await?;

    let other_board = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_board("Board Lain".to_string(), None)
    })
    .await
    .expect("other_board should succeed");

    let list_todo = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "To Do".to_string(), 1024.0)
    })
    .await
    .expect("list_todo should succeed");
    let list_doing = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "Doing".to_string(), 2048.0)
    })
    .await
    .expect("list_doing should succeed");
    let list_empty = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(board.id, "Done".to_string(), 3072.0)
    })
    .await
    .expect("list_empty should succeed");
    let other_list = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_list(other_board.id, "Other".to_string(), 1024.0)
    })
    .await
    .expect("other_list should succeed");

    // Card on other_board must not appear in board.
    run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(other_list.id, "Kartu Board Lain".to_string(), 100.0)
    })
    .await
    .expect("other_board card should succeed");

    // Create cards out of position order, including tied positions and assignees.
    let c_last = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(list_todo.id, "Ketiga".to_string(), 3072.0)
    })
    .await
    .expect("c_last should succeed");
    let c_first = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list_todo.id, "Pertama".to_string(), -512.5)
    })
    .await
    .expect("c_first should succeed");
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let c_tie1 = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list_todo.id, "Seri 1".to_string(), 1024.0)
    })
    .await
    .expect("c_tie1 should succeed");
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let c_tie2 = run_with_user(pool.clone(), &cfg, Some(owner), || {
        create_card(list_todo.id, "Seri 2".to_string(), 1024.0)
    })
    .await
    .expect("c_tie2 should succeed");

    let c_doing = run_with_user(pool.clone(), &cfg, Some(member), || {
        create_card(list_doing.id, "Sedang Jalan".to_string(), 1024.0)
    })
    .await
    .expect("c_doing should succeed");

    run_with_user(pool.clone(), &cfg, Some(member), || {
        assign_card(c_first.id, Some(member))
    })
    .await
    .expect("assign c_first should succeed");
    run_with_user(pool.clone(), &cfg, Some(owner), || {
        assign_card(c_doing.id, Some(owner))
    })
    .await
    .expect("assign c_doing should succeed");

    // Existing comment rows do not change T-031's placeholder comment_count = 0.
    insert_comment(&pool, c_first.id, owner, "Komentar sementara").await?;

    for actor in [owner, member, viewer] {
        let detail = run_with_user(pool.clone(), &cfg, Some(actor), || get_board(board.id))
            .await
            .expect("board member should read board with ordered cards");

        assert_eq!(detail.lists.len(), 3);
        assert_eq!(detail.lists[0].id, list_todo.id);
        assert_eq!(detail.lists[1].id, list_doing.id);
        assert_eq!(detail.lists[2].id, list_empty.id);

        assert_eq!(
            detail.lists[0].cards,
            vec![
                CardSummary {
                    id: c_first.id,
                    list_id: list_todo.id,
                    title: "Pertama".to_string(),
                    position: -512.5,
                    assignee: Some(UserRef {
                        id: member,
                        name: "Member".to_string(),
                    }),
                    comment_count: 0,
                },
                CardSummary {
                    id: c_tie1.id,
                    list_id: list_todo.id,
                    title: "Seri 1".to_string(),
                    position: 1024.0,
                    assignee: None,
                    comment_count: 0,
                },
                CardSummary {
                    id: c_tie2.id,
                    list_id: list_todo.id,
                    title: "Seri 2".to_string(),
                    position: 1024.0,
                    assignee: None,
                    comment_count: 0,
                },
                CardSummary {
                    id: c_last.id,
                    list_id: list_todo.id,
                    title: "Ketiga".to_string(),
                    position: 3072.0,
                    assignee: None,
                    comment_count: 0,
                },
            ]
        );
        assert_eq!(
            detail.lists[1].cards,
            vec![CardSummary {
                id: c_doing.id,
                list_id: list_doing.id,
                title: "Sedang Jalan".to_string(),
                position: 1024.0,
                assignee: Some(UserRef {
                    id: owner,
                    name: "Owner".to_string(),
                }),
                comment_count: 0,
            }]
        );
        assert!(detail.lists[2].cards.is_empty());
    }

    // Move c_last into list_doing before c_doing and verify boards/get reflects the move.
    run_with_user(pool.clone(), &cfg, Some(member), || {
        move_card(c_last.id, list_doing.id, 512.0)
    })
    .await
    .expect("move_card should succeed");

    let updated = run_with_user(pool, &cfg, Some(viewer), || get_board(board.id))
        .await
        .expect("viewer should see moved card");
    let todo_ids: Vec<Uuid> = updated.lists[0].cards.iter().map(|c| c.id).collect();
    let doing_ids: Vec<Uuid> = updated.lists[1].cards.iter().map(|c| c.id).collect();
    assert_eq!(todo_ids, vec![c_first.id, c_tie1.id, c_tie2.id]);
    assert_eq!(doing_ids, vec![c_last.id, c_doing.id]);

    Ok(())
}

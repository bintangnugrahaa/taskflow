#![cfg(feature = "ssr")]

use axum::http::{
    HeaderValue, Request,
    header::{COOKIE, SET_COOKIE},
    request::Parts,
};
use axum_extra::extract::cookie::{Cookie, SameSite};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, get_current_timestamp};
use leptos::{
    prelude::{ServerFnError, provide_context},
    reactive::{computed::ScopedFuture, owner::Owner},
};
use leptos_axum::ResponseOptions;
use sqlx::PgPool;
use taskflow::{
    api::auth::{login, logout, me, register},
    models::UserDto,
    server::{AppError, Config, password, repo},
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

async fn run_with_server_ctx<F, Fut, T>(
    pool: PgPool,
    config: Config,
    cookie_header: Option<String>,
    f: F,
) -> (T, Option<HeaderValue>)
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = T>,
{
    let response_options = ResponseOptions::default();
    let parts = request_parts(cookie_header.as_deref());
    let resp_clone = response_options.clone();

    let result = Owner::new()
        .with(|| {
            ScopedFuture::new(async move {
                provide_context(pool);
                provide_context(config);
                provide_context(resp_clone);
                provide_context(parts);
                f().await
            })
        })
        .await;

    let set_cookie = response_options
        .0
        .read()
        .expect("response options lock poisoned")
        .headers
        .get(SET_COOKIE)
        .cloned();

    (result, set_cookie)
}

#[sqlx::test]
async fn repo_users_normalizes_email_and_rejects_duplicates(pool: PgPool) -> sqlx::Result<()> {
    let hash = password::hash_password("Password123!")
        .await
        .expect("password hashing should succeed");

    let created = repo::users::create(&pool, "Ani", "  Ani.Wijaya@Example.COM  ", &hash)
        .await
        .expect("user creation should succeed");
    assert_eq!(created.name, "Ani");
    assert_eq!(created.email, "ani.wijaya@example.com");

    let serialized = serde_json::to_string(&created).expect("UserDto should serialize");
    assert!(
        !serialized.contains("password_hash"),
        "UserDto JSON must not contain password_hash: {serialized}"
    );

    let duplicate_err = repo::users::create(&pool, "Ani Dua", "ANI.WIJAYA@example.com", &hash)
        .await
        .expect_err("duplicate email must fail");
    assert_eq!(
        duplicate_err,
        AppError::Conflict("Email sudah terdaftar".to_string())
    );

    let found_by_email = repo::users::find_by_email(&pool, "  ANI.wijaya@EXAMPLE.com ")
        .await
        .expect("find_by_email should succeed")
        .expect("user should exist");
    assert_eq!(found_by_email.id, created.id);
    assert_eq!(found_by_email.email, "ani.wijaya@example.com");
    assert_eq!(found_by_email.password_hash, hash);

    let found_by_id = repo::users::find_by_id(&pool, created.id)
        .await
        .expect("find_by_id should succeed")
        .expect("user should exist");
    assert_eq!(found_by_id, created);

    let missing = repo::users::find_by_id(&pool, Uuid::nil())
        .await
        .expect("missing lookup should return Ok(None)");
    assert_eq!(missing, None);

    Ok(())
}

#[sqlx::test]
async fn auth_flow_register_login_me_logout_and_errors(pool: PgPool) -> sqlx::Result<()> {
    let cfg = test_config();

    // 1. `me` when unauthenticated returns Ok(None) (JSON null), not an error.
    let (anon_me, _) = run_with_server_ctx(pool.clone(), cfg.clone(), None, || me()).await;
    assert_eq!(anon_me.expect("unauthenticated me must succeed"), None);

    // 2. `me` with an invalid session cookie also returns Ok(None).
    let (bad_cookie_me, _) = run_with_server_ctx(
        pool.clone(),
        cfg.clone(),
        Some("taskflow_session=invalid.jwt.token".to_string()),
        || me(),
    )
    .await;
    assert_eq!(bad_cookie_me.expect("invalid cookie me must succeed"), None);

    // 3. `register` with invalid input returns VALIDATION error and sets no cookie.
    let (bad_reg, bad_reg_cookie) = run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
        register(
            "   ".to_string(),
            "not-an-email".to_string(),
            "short".to_string(),
        )
    })
    .await;
    assert!(
        matches!(
            bad_reg,
            Err(ServerFnError::ServerError(ref msg)) if msg.starts_with("VALIDATION: ")
        ),
        "unexpected register validation error: {bad_reg:?}"
    );
    assert!(bad_reg_cookie.is_none());

    // 4. `register` succeeds, normalizes email/name, returns UserDto, and sets HttpOnly cookie.
    let (reg_res, reg_cookie) = run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
        register(
            "  Ani Wijaya  ".to_string(),
            "  ANI@Example.COM ".to_string(),
            "Password123!".to_string(),
        )
    })
    .await;
    let user: UserDto = reg_res.expect("register should succeed");
    assert_eq!(user.name, "Ani Wijaya");
    assert_eq!(user.email, "ani@example.com");

    let reg_cookie_val = reg_cookie.expect("register must set session cookie");
    let parsed_reg_cookie =
        Cookie::parse(reg_cookie_val.to_str().expect("cookie header utf8")).unwrap();
    assert_eq!(parsed_reg_cookie.name(), "taskflow_session");
    assert_eq!(parsed_reg_cookie.http_only(), Some(true));
    assert_eq!(parsed_reg_cookie.same_site(), Some(SameSite::Lax));
    assert_eq!(parsed_reg_cookie.path(), Some("/"));
    assert!(!parsed_reg_cookie.value().is_empty());

    let session_cookie_header =
        format!("{}={}", parsed_reg_cookie.name(), parsed_reg_cookie.value());

    // 5. Duplicate email returns CONFLICT and does not set a cookie.
    let (dup_res, dup_cookie) = run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
        register(
            "Ani Lain".to_string(),
            "ani@example.com".to_string(),
            "Password123!".to_string(),
        )
    })
    .await;
    assert_eq!(
        dup_res,
        Err(ServerFnError::ServerError(
            "CONFLICT: Email sudah terdaftar".to_string()
        ))
    );
    assert!(dup_cookie.is_none());

    // 6. `me` with session cookie returns Some(UserDto).
    let (authed_me, _) = run_with_server_ctx(
        pool.clone(),
        cfg.clone(),
        Some(session_cookie_header.clone()),
        || me(),
    )
    .await;
    assert_eq!(
        authed_me.expect("authenticated me must succeed"),
        Some(user.clone())
    );

    // 7. `login` fails identically for unknown email and wrong password.
    let (unknown_email_login, unknown_cookie) =
        run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
            login(
                "tidakada@example.com".to_string(),
                "Password123!".to_string(),
            )
        })
        .await;
    assert_eq!(
        unknown_email_login,
        Err(ServerFnError::ServerError(
            "UNAUTHENTICATED: Email atau password salah".to_string()
        ))
    );
    assert!(unknown_cookie.is_none());

    for wrong_pw in ["wrong", "WrongPassword123!"] {
        let (wrong_pw_login, wrong_pw_cookie) =
            run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
                login("ani@example.com".to_string(), wrong_pw.to_string())
            })
            .await;
        assert_eq!(
            wrong_pw_login,
            Err(ServerFnError::ServerError(
                "UNAUTHENTICATED: Email atau password salah".to_string()
            ))
        );
        assert!(wrong_pw_cookie.is_none());
    }

    // 8. `login` with normalized email + valid password succeeds and sets cookie.
    let (login_res, login_cookie) = run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
        login("  ANI@example.COM ".to_string(), "Password123!".to_string())
    })
    .await;
    assert_eq!(login_res.expect("valid login should succeed"), user);
    let login_cookie_val = login_cookie.expect("login must set session cookie");
    let parsed_login_cookie =
        Cookie::parse(login_cookie_val.to_str().expect("cookie header utf8")).unwrap();
    let login_cookie_header = format!(
        "{}={}",
        parsed_login_cookie.name(),
        parsed_login_cookie.value()
    );

    // 9. `me` after login returns Some(UserDto).
    let (me_after_login, _) = run_with_server_ctx(
        pool.clone(),
        cfg.clone(),
        Some(login_cookie_header.clone()),
        || me(),
    )
    .await;
    assert_eq!(
        me_after_login.expect("me after login must succeed"),
        Some(user)
    );

    // 10. `logout` without cookie fails with UNAUTHENTICATED.
    let (anon_logout, anon_logout_cookie) =
        run_with_server_ctx(pool.clone(), cfg.clone(), None, || logout()).await;
    assert!(
        matches!(
            anon_logout,
            Err(ServerFnError::ServerError(ref msg)) if msg.starts_with("UNAUTHENTICATED: ")
        ),
        "unauthenticated logout must fail: {anon_logout:?}"
    );
    assert!(anon_logout_cookie.is_none());

    // 11. `logout` with valid cookie returns Ok(()) and clears cookie (Max-Age=0).
    let (logout_res, logout_cookie) =
        run_with_server_ctx(pool, cfg, Some(login_cookie_header), || logout()).await;
    assert_eq!(logout_res.expect("authenticated logout must succeed"), ());
    let clear_val = logout_cookie.expect("logout must emit clear cookie header");
    let parsed_clear = Cookie::parse(clear_val.to_str().expect("clear cookie utf8")).unwrap();
    assert_eq!(parsed_clear.name(), "taskflow_session");
    assert_eq!(parsed_clear.value(), "");
    assert_eq!(parsed_clear.max_age().map(|d| d.whole_seconds()), Some(0));

    Ok(())
}

#[sqlx::test]
async fn auth_flow_rejects_invalid_login_input_expired_cookie_and_missing_user(
    pool: PgPool,
) -> sqlx::Result<()> {
    let cfg = test_config();

    // 1. Invalid email format or empty password on login returns VALIDATION without setting cookie.
    let too_long_password = "p".repeat(129);
    for (bad_email, bad_password) in [
        ("bukan-email", "Password123!"),
        ("ani@example.com", ""),
        ("ani@example.com", too_long_password.as_str()),
    ] {
        let (res, cookie) = run_with_server_ctx(pool.clone(), cfg.clone(), None, || {
            login(bad_email.to_string(), bad_password.to_string())
        })
        .await;
        assert!(
            matches!(
                res,
                Err(ServerFnError::ServerError(ref msg)) if msg.starts_with("VALIDATION: ")
            ),
            "expected VALIDATION error for ({bad_email:?}, len={}), got {res:?}",
            bad_password.chars().count()
        );
        assert!(cookie.is_none());
    }

    // 2. Expired JWT signed with the server secret fails `logout` and returns Ok(None) for `me`.
    let now = get_current_timestamp();
    let expired_claims = serde_json::json!({
        "sub": Uuid::from_u128(0x1234_5678_90ab_cdef_1234_5678_90ab_cdef),
        "iat": now.saturating_sub(3600),
        "exp": now.saturating_sub(60),
    });
    let key = EncodingKey::from_secret(cfg.jwt_secret.as_bytes()).unwrap();
    let expired_token = encode(&Header::new(Algorithm::HS256), &expired_claims, &key).unwrap();
    let expired_cookie = format!("taskflow_session={expired_token}");

    let (expired_me, _) = run_with_server_ctx(
        pool.clone(),
        cfg.clone(),
        Some(expired_cookie.clone()),
        || me(),
    )
    .await;
    assert_eq!(
        expired_me.expect("expired cookie me must return Ok(None)"),
        None
    );

    let (expired_logout, expired_logout_cookie) =
        run_with_server_ctx(pool.clone(), cfg.clone(), Some(expired_cookie), || logout()).await;
    assert!(
        matches!(
            expired_logout,
            Err(ServerFnError::ServerError(ref msg)) if msg.starts_with("UNAUTHENTICATED: ")
        ),
        "expired cookie logout must fail with UNAUTHENTICATED: {expired_logout:?}"
    );
    assert!(expired_logout_cookie.is_none());

    // 3. Valid JWT whose user row does not exist in PostgreSQL returns Ok(None) from `me`.
    let ghost_user_id = Uuid::from_u128(0xface_b00c_1111_2222_3333_4444_5555_6666);
    let ghost_token = taskflow::server::auth::create_token(ghost_user_id, &cfg)
        .expect("token creation should succeed");
    let ghost_cookie = format!("taskflow_session={ghost_token}");

    let (ghost_me, _) = run_with_server_ctx(pool, cfg, Some(ghost_cookie), || me()).await;
    assert_eq!(
        ghost_me.expect("missing user me must return Ok(None)"),
        None
    );

    Ok(())
}

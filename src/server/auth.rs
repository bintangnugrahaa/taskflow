use axum::http::HeaderValue;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode, get_current_timestamp,
};
use leptos::prelude::use_context;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::server::{AppError, Config};

pub const SESSION_COOKIE_NAME: &str = "taskflow_session";

/// Authenticated user identity extracted from a verified session cookie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthUser {
    pub id: Uuid,
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    iat: u64,
    exp: u64,
}

/// Signs an HS256 JWT containing `sub`, `iat`, and `exp` claims for `user_id`.
pub fn create_token(user_id: Uuid, config: &Config) -> Result<String, AppError> {
    let iat = get_current_timestamp();
    let ttl_secs = config
        .jwt_ttl_hours
        .checked_mul(3600)
        .ok_or_else(|| AppError::Internal("JWT TTL overflow".to_string()))?;
    let exp = iat
        .checked_add(ttl_secs)
        .ok_or_else(|| AppError::Internal("JWT expiration timestamp overflow".to_string()))?;

    let claims = Claims {
        sub: user_id,
        iat,
        exp,
    };

    let key = EncodingKey::from_secret(config.jwt_secret.as_bytes())
        .map_err(|err| AppError::Internal(format!("invalid JWT encoding key: {err}")))?;

    encode(&Header::new(Algorithm::HS256), &claims, &key)
        .map_err(|err| AppError::Internal(format!("failed to encode JWT: {err}")))
}

/// Verifies an HS256 JWT signature, required claims (`exp` and `sub` via `Validation`; `iat` via `Claims` deserialization), and expiration.
pub fn verify_token(token: &str, config: &Config) -> Result<Uuid, AppError> {
    if token.is_empty() {
        return Err(AppError::Unauthenticated);
    }

    let key = DecodingKey::from_secret(config.jwt_secret.as_bytes())
        .map_err(|_| AppError::Unauthenticated)?;

    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    // Single-server setup has no cross-node clock skew; reject expired tokens immediately.
    validation.leeway = 0;
    validation.set_required_spec_claims(&["exp", "sub"]);

    let token_data =
        decode::<Claims>(token, &key, &validation).map_err(|_| AppError::Unauthenticated)?;

    Ok(token_data.claims.sub)
}

/// Builds a `Set-Cookie` header value for the `taskflow_session` cookie.
pub fn build_session_cookie(token: &str, config: &Config) -> Result<HeaderValue, AppError> {
    if token.is_empty()
        || token
            .bytes()
            .any(|b| b <= 0x20 || b >= 0x7f || matches!(b, b'"' | b',' | b';' | b'\\'))
    {
        return Err(AppError::Internal(
            "invalid session token format for cookie".to_string(),
        ));
    }

    let max_age_secs = config
        .jwt_ttl_hours
        .checked_mul(3600)
        .ok_or_else(|| AppError::Internal("session cookie Max-Age overflow".to_string()))?;
    let secure = if config.cookie_secure { "; Secure" } else { "" };
    let header_str = format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_secs}{secure}"
    );

    HeaderValue::from_str(&header_str)
        .map_err(|_| AppError::Internal("failed to build session cookie header".to_string()))
}

/// Builds a `Set-Cookie` header value that clears the `taskflow_session` cookie.
pub fn clear_cookie(config: &Config) -> HeaderValue {
    if config.cookie_secure {
        HeaderValue::from_static(
            "taskflow_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0; Secure",
        )
    } else {
        HeaderValue::from_static("taskflow_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
    }
}

/// Reads and verifies the `taskflow_session` cookie from the current server function request.
pub async fn current_user() -> Result<AuthUser, AppError> {
    let config = use_context::<Config>()
        .ok_or_else(|| AppError::Internal("missing server config in context".to_string()))?;
    let jar = leptos_axum::extract::<CookieJar>()
        .await
        .map_err(|_| AppError::Internal("missing request parts in context".to_string()))?;

    let token = jar
        .get(SESSION_COOKIE_NAME)
        .map(Cookie::value)
        .ok_or(AppError::Unauthenticated)?;

    let id = verify_token(token, &config)?;
    Ok(AuthUser { id })
}

#[cfg(test)]
mod tests {
    use axum::http::{Request, header::COOKIE};
    use axum_extra::extract::cookie::SameSite;
    use jsonwebtoken::dangerous::insecure_decode;
    use jsonwebtoken::decode_header;
    use leptos::prelude::provide_context;
    use leptos::reactive::{computed::ScopedFuture, owner::Owner};

    use super::*;

    fn test_config() -> Config {
        Config {
            database_url: "postgres://taskflow:taskflow@localhost:5432/taskflow".to_string(),
            jwt_secret: "test-secret-key-with-at-least-32-characters".to_string(),
            jwt_ttl_hours: 168,
            cookie_secure: false,
        }
    }

    #[test]
    fn creates_and_verifies_valid_token() {
        let cfg = test_config();
        let user_id = Uuid::from_u128(0x1111_2222_3333_4444_5555_6666_7777_8888);

        let token = create_token(user_id, &cfg).expect("token creation should succeed");
        let verified_id = verify_token(&token, &cfg).expect("valid token should verify");
        assert_eq!(verified_id, user_id);

        let header = decode_header(&token).expect("header should decode");
        assert_eq!(header.alg, Algorithm::HS256);

        let decoded = insecure_decode::<Claims>(&token).expect("claims should decode");
        assert_eq!(decoded.claims.sub, user_id);
        assert_eq!(
            decoded.claims.exp,
            decoded.claims.iat + cfg.jwt_ttl_hours * 3600
        );
    }

    #[test]
    fn rejects_expired_token() {
        let cfg = test_config();
        let user_id = Uuid::from_u128(0xaaaa_bbbb_cccc_dddd_eeee_ffff_0000_1111);
        let key = EncodingKey::from_secret(cfg.jwt_secret.as_bytes()).unwrap();
        let now = get_current_timestamp();

        for expired_at in [now.saturating_sub(1), now.saturating_sub(120)] {
            let claims = Claims {
                sub: user_id,
                iat: expired_at.saturating_sub(3600),
                exp: expired_at,
            };
            let token = encode(&Header::new(Algorithm::HS256), &claims, &key).unwrap();
            let err = verify_token(&token, &cfg).expect_err("expired token must be rejected");
            assert_eq!(err, AppError::Unauthenticated);
        }
    }

    #[test]
    fn rejects_token_with_different_secret() {
        let cfg_a = test_config();
        let mut cfg_b = test_config();
        cfg_b.jwt_secret = "another-secret-key-with-at-least-32-chars".to_string();

        let user_id = Uuid::from_u128(42);
        let token = create_token(user_id, &cfg_a).expect("token creation should succeed");

        let err = verify_token(&token, &cfg_b).expect_err("different secret must be rejected");
        assert_eq!(err, AppError::Unauthenticated);
    }

    #[test]
    fn rejects_random_or_tampered_tokens() {
        let cfg = test_config();
        let user_id = Uuid::from_u128(99);
        let valid = create_token(user_id, &cfg).expect("token creation should succeed");
        let tampered = format!("{valid}x");

        for bad_token in [
            "",
            "not-a-jwt",
            "only.two",
            "a.b.c",
            "totally-random-string-12345",
            tampered.as_str(),
        ] {
            let err = verify_token(bad_token, &cfg).expect_err("invalid token must be rejected");
            assert_eq!(err, AppError::Unauthenticated);
        }
    }

    #[test]
    fn rejects_wrong_algorithm_or_missing_required_claims() {
        let cfg = test_config();
        let user_id = Uuid::from_u128(123);
        let key = EncodingKey::from_secret(cfg.jwt_secret.as_bytes()).unwrap();
        let now = get_current_timestamp();

        let hs384_claims = Claims {
            sub: user_id,
            iat: now,
            exp: now + 3600,
        };
        let hs384_token = encode(&Header::new(Algorithm::HS384), &hs384_claims, &key).unwrap();
        assert_eq!(
            verify_token(&hs384_token, &cfg),
            Err(AppError::Unauthenticated)
        );

        let no_exp_claims = serde_json::json!({
            "sub": user_id,
            "iat": now,
        });
        let no_exp_token = encode(&Header::new(Algorithm::HS256), &no_exp_claims, &key).unwrap();
        assert_eq!(
            verify_token(&no_exp_token, &cfg),
            Err(AppError::Unauthenticated)
        );

        let no_iat_claims = serde_json::json!({
            "sub": user_id,
            "exp": now + 3600,
        });
        let no_iat_token = encode(&Header::new(Algorithm::HS256), &no_iat_claims, &key).unwrap();
        assert_eq!(
            verify_token(&no_iat_token, &cfg),
            Err(AppError::Unauthenticated)
        );
    }

    #[test]
    fn builds_session_cookie_with_expected_attributes() {
        let mut cfg = test_config();
        let token = "header.payload.signature";

        let header_val = build_session_cookie(token, &cfg).expect("cookie should build");
        let parsed = Cookie::parse(header_val.to_str().unwrap()).expect("cookie should parse");
        assert_eq!(parsed.name(), SESSION_COOKIE_NAME);
        assert_eq!(parsed.value(), token);
        assert_eq!(parsed.http_only(), Some(true));
        assert_eq!(parsed.same_site(), Some(SameSite::Lax));
        assert_eq!(parsed.path(), Some("/"));
        assert_eq!(parsed.max_age().map(|d| d.whole_seconds()), Some(604_800));
        assert_eq!(parsed.secure(), None);

        cfg.cookie_secure = true;
        cfg.jwt_ttl_hours = 24;
        let secure_val = build_session_cookie(token, &cfg).expect("secure cookie should build");
        let parsed_secure =
            Cookie::parse(secure_val.to_str().unwrap()).expect("secure cookie should parse");
        assert_eq!(
            parsed_secure.max_age().map(|d| d.whole_seconds()),
            Some(86_400)
        );
        assert_eq!(parsed_secure.secure(), Some(true));

        assert!(matches!(
            build_session_cookie("", &cfg),
            Err(AppError::Internal(_))
        ));
        assert!(matches!(
            build_session_cookie("bad;token", &cfg),
            Err(AppError::Internal(_))
        ));
    }

    #[test]
    fn builds_clear_cookie_with_zero_max_age() {
        let mut cfg = test_config();
        let cleared = clear_cookie(&cfg);
        let parsed = Cookie::parse(cleared.to_str().unwrap()).expect("clear cookie should parse");
        assert_eq!(parsed.name(), SESSION_COOKIE_NAME);
        assert_eq!(parsed.value(), "");
        assert_eq!(parsed.http_only(), Some(true));
        assert_eq!(parsed.same_site(), Some(SameSite::Lax));
        assert_eq!(parsed.path(), Some("/"));
        assert_eq!(parsed.max_age().map(|d| d.whole_seconds()), Some(0));
        assert_eq!(parsed.secure(), None);

        cfg.cookie_secure = true;
        let cleared_secure = clear_cookie(&cfg);
        let parsed_secure = Cookie::parse(cleared_secure.to_str().unwrap())
            .expect("secure clear cookie should parse");
        assert_eq!(parsed_secure.max_age().map(|d| d.whole_seconds()), Some(0));
        assert_eq!(parsed_secure.secure(), Some(true));
    }

    #[tokio::test]
    async fn current_user_reads_and_validates_request_cookie() {
        let cfg = test_config();
        let user_id = Uuid::from_u128(0xdead_beef_cafe_babe_0123_4567_89ab_cdef);
        let token = create_token(user_id, &cfg).expect("token creation should succeed");

        let valid_parts = Request::builder()
            .header(COOKIE, format!("{SESSION_COOKIE_NAME}={token}"))
            .body(())
            .unwrap()
            .into_parts()
            .0;

        let owner = Owner::new();
        let cfg_clone = cfg.clone();
        let ok_user = owner
            .with(|| {
                ScopedFuture::new(async move {
                    provide_context(cfg_clone);
                    provide_context(valid_parts);
                    current_user().await
                })
            })
            .await
            .expect("valid session cookie should authenticate");
        assert_eq!(ok_user, AuthUser { id: user_id });

        let missing_parts = Request::builder().body(()).unwrap().into_parts().0;
        let cfg_clone = cfg.clone();
        let missing_err = Owner::new()
            .with(|| {
                ScopedFuture::new(async move {
                    provide_context(cfg_clone);
                    provide_context(missing_parts);
                    current_user().await
                })
            })
            .await
            .expect_err("missing cookie must fail");
        assert_eq!(missing_err, AppError::Unauthenticated);

        let bad_parts = Request::builder()
            .header(COOKIE, format!("{SESSION_COOKIE_NAME}=invalid.jwt.token"))
            .body(())
            .unwrap()
            .into_parts()
            .0;
        let invalid_err = Owner::new()
            .with(|| {
                ScopedFuture::new(async move {
                    provide_context(cfg);
                    provide_context(bad_parts);
                    current_user().await
                })
            })
            .await
            .expect_err("invalid cookie must fail");
        assert_eq!(invalid_err, AppError::Unauthenticated);
    }
}

use leptos::{prelude::*, server_fn::codec::Json};

use crate::models::UserDto;

#[cfg(feature = "ssr")]
mod ssr {
    use axum::http::header::SET_COOKIE;
    use leptos::prelude::use_context;
    use leptos_axum::ResponseOptions;
    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::server::{AppError, Config, auth};

    // Valid Argon2id v19 PHC hash (m=19456, t=2, p=1) so login performs equivalent
    // verification work when an email is not registered, mitigating timing side channels.
    pub const DUMMY_PASSWORD_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    pub fn pool_from_ctx() -> Result<PgPool, AppError> {
        use_context::<PgPool>()
            .ok_or_else(|| AppError::Internal("missing database pool in context".to_string()))
    }

    pub fn config_from_ctx() -> Result<Config, AppError> {
        use_context::<Config>()
            .ok_or_else(|| AppError::Internal("missing server config in context".to_string()))
    }

    pub fn response_from_ctx() -> Result<ResponseOptions, AppError> {
        use_context::<ResponseOptions>()
            .ok_or_else(|| AppError::Internal("missing response options in context".to_string()))
    }

    pub fn set_session_cookie(
        user_id: Uuid,
        config: &Config,
        response: &ResponseOptions,
    ) -> Result<(), AppError> {
        let token = auth::create_token(user_id, config)?;
        let cookie = auth::build_session_cookie(&token, config)?;
        response.append_header(SET_COOKIE, cookie);
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::DUMMY_PASSWORD_HASH;
        use crate::server::password;

        #[tokio::test]
        async fn dummy_password_hash_is_valid_phc_and_rejects_passwords() {
            let matched = password::verify_password("some-password", DUMMY_PASSWORD_HASH)
                .await
                .expect("dummy hash must parse cleanly as Argon2id PHC");
            assert!(!matched);
        }
    }
}

/// Registers a new user account, sets the session cookie, and returns the created `UserDto`.
#[server(prefix = "/api", endpoint = "auth/register", input = Json, output = Json)]
pub async fn register(
    name: String,
    email: String,
    password: String,
) -> Result<UserDto, ServerFnError> {
    use crate::server::{
        password, repo,
        validation::{RegisterInput, validate_input},
    };

    let input = RegisterInput::new(name, email, password);
    validate_input(&input)?;

    let pool = ssr::pool_from_ctx()?;
    let config = ssr::config_from_ctx()?;
    let response = ssr::response_from_ctx()?;

    let password_hash = password::hash_password(&input.password).await?;
    let user = repo::users::create(&pool, &input.name, &input.email, &password_hash).await?;
    ssr::set_session_cookie(user.id, &config, &response)?;

    Ok(user)
}

/// Authenticates an existing user, sets the session cookie, and returns their `UserDto`.
#[server(prefix = "/api", endpoint = "auth/login", input = Json, output = Json)]
pub async fn login(email: String, password: String) -> Result<UserDto, ServerFnError> {
    use crate::server::{
        AppError, password, repo,
        validation::{LoginInput, validate_input},
    };

    let input = LoginInput::new(email, password);
    validate_input(&input)?;

    let pool = ssr::pool_from_ctx()?;
    let config = ssr::config_from_ctx()?;
    let response = ssr::response_from_ctx()?;

    let user = repo::users::find_by_email(&pool, &input.email).await?;
    let hash_to_verify = user
        .as_ref()
        .map(|record| record.password_hash.as_str())
        .unwrap_or(ssr::DUMMY_PASSWORD_HASH);
    let password_ok = password::verify_password(&input.password, hash_to_verify).await?;

    let Some(user) = user.filter(|_| password_ok) else {
        return Err(AppError::InvalidCredentials.into());
    };

    ssr::set_session_cookie(user.id, &config, &response)?;
    Ok(user.into())
}

/// Clears the current session cookie for the authenticated user.
#[server(prefix = "/api", endpoint = "auth/logout", input = Json, output = Json)]
pub async fn logout() -> Result<(), ServerFnError> {
    use axum::http::header::SET_COOKIE;

    use crate::server::auth;

    auth::current_user().await?;
    let config = ssr::config_from_ctx()?;
    let response = ssr::response_from_ctx()?;
    response.append_header(SET_COOKIE, auth::clear_cookie(&config));

    Ok(())
}

/// Returns the currently logged-in user, or `None` (`null` in JSON) when unauthenticated.
#[server(prefix = "/api", endpoint = "auth/me", input = Json, output = Json)]
pub async fn me() -> Result<Option<UserDto>, ServerFnError> {
    use crate::server::{AppError, auth, repo};

    let user_id = match auth::current_user().await {
        Ok(user) => user.id,
        Err(AppError::Unauthenticated) => return Ok(None),
        Err(err) => return Err(err.into()),
    };

    let pool = ssr::pool_from_ctx()?;
    let user = repo::users::find_by_id(&pool, user_id).await?;
    Ok(user)
}

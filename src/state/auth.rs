use leptos::prelude::*;

use crate::{api::auth::me, models::UserDto};

/// Reactive authentication state backed by the `auth/me` resource.
#[derive(Clone, Copy)]
pub struct AuthState {
    pub user: Resource<Result<Option<UserDto>, ServerFnError>>,
}

impl AuthState {
    /// Initializes the blocking `auth/me` resource so SSR resolves session state before streaming.
    pub fn new() -> Self {
        let user = Resource::new_blocking(|| (), |_| async move { me().await });
        Self { user }
    }

    /// Returns the authenticated user when loaded, or `None` when logged out, loading, or errored.
    pub fn current_user(&self) -> Option<UserDto> {
        match self.user.get() {
            Some(Ok(user)) => user,
            _ => None,
        }
    }

    /// Returns `None` while loading, `Some(true)` if authenticated, or `Some(false)` otherwise.
    pub fn is_authenticated(&self) -> Option<bool> {
        match self.user.get() {
            None => None,
            Some(Ok(Some(_))) => Some(true),
            Some(Ok(None)) | Some(Err(_)) => Some(false),
        }
    }

    /// Synchronously updates the cached user state after login, registration, or logout.
    pub fn set_user(&self, user: Option<UserDto>) {
        self.user.set(Some(Ok(user)));
    }

    /// Refetches `auth/me` from the server.
    pub fn refetch(&self) {
        self.user.refetch();
    }
}

impl Default for AuthState {
    fn default() -> Self {
        Self::new()
    }
}

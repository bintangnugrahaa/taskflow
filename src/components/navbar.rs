use leptos::prelude::*;
use leptos_router::{NavigateOptions, components::A, hooks::use_navigate};

use crate::{api::auth::logout, components::toast::ToastState, state::AuthState};

/// Top navigation bar showing the TaskFlow brand, current user's name, and logout button.
#[component]
pub fn Navbar() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let toast = expect_context::<ToastState>();
    let navigate = use_navigate();

    let logout_action = Action::new(|_: &()| async move { logout().await });

    Effect::new(move |_| {
        if let Some(result) = logout_action.value().get() {
            match result {
                Ok(()) => {
                    auth.set_user(None);
                    navigate(
                        "/login",
                        NavigateOptions {
                            replace: true,
                            ..Default::default()
                        },
                    );
                }
                Err(ServerFnError::ServerError(ref msg)) if msg.starts_with("UNAUTHENTICATED:") => {
                    auth.set_user(None);
                    navigate(
                        "/login",
                        NavigateOptions {
                            replace: true,
                            ..Default::default()
                        },
                    );
                }
                Err(err) => {
                    toast.show_server_error(&err);
                }
            }
        }
    });

    view! {
        <nav class="h-14 bg-white border-b border-slate-200 px-4 flex items-center justify-between">
            <A
                href="/boards"
                attr:class="text-lg font-semibold text-primary-600 rounded-md focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
            >
                "TaskFlow"
            </A>
            <div class="flex items-center gap-4">
                <Suspense fallback=|| ()>
                    {move || {
                        auth.current_user().map(|user| {
                            view! {
                                <span class="text-sm font-medium text-slate-700">
                                    {user.name}
                                </span>
                            }
                        })
                    }}
                </Suspense>
                <button
                    type="button"
                    class="inline-flex items-center justify-center gap-2 rounded-md bg-white px-4 py-2 text-sm font-medium text-slate-700 border border-slate-300 hover:bg-slate-50 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
                    disabled=move || logout_action.pending().get()
                    on:click=move |_| {
                        logout_action.dispatch(());
                    }
                >
                    {move || {
                        if logout_action.pending().get() {
                            "Menyimpan…"
                        } else {
                            "Keluar"
                        }
                    }}
                </button>
            </div>
        </nav>
    }
}

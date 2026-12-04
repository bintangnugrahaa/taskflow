use leptos::{ev::SubmitEvent, prelude::*};
use leptos_meta::Title;
use leptos_router::{NavigateOptions, components::A, hooks::use_navigate};

use crate::{
    api::auth::login,
    components::{ToastState, parse_server_error},
    pages::{auth_input_class, validate_email_field},
    state::AuthState,
};

/// Login page rendered at `/login`.
#[component]
pub fn LoginPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let toast = expect_context::<ToastState>();
    let navigate = use_navigate();

    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let email_error = RwSignal::new(None::<String>);
    let password_error = RwSignal::new(None::<String>);
    let form_error = RwSignal::new(None::<String>);

    let login_action = Action::new(|(email, password): &(String, String)| {
        let email = email.clone();
        let password = password.clone();
        async move { login(email, password).await }
    });

    Effect::new(move |_| {
        if let Some(result) = login_action.value().get() {
            match result {
                Ok(user) => {
                    auth.set_user(Some(user));
                    navigate(
                        "/boards",
                        NavigateOptions {
                            replace: true,
                            ..Default::default()
                        },
                    );
                }
                Err(err) => {
                    let msg = parse_server_error(&err);
                    form_error.set(Some(msg.clone()));
                    toast.show_error(msg);
                }
            }
        }
    });

    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        if login_action.pending().get_untracked() {
            return;
        }

        let trimmed_email = email.get_untracked().trim().to_string();
        let raw_password = password.get_untracked();

        let e_err = validate_email_field(&trimmed_email);
        let p_len = raw_password.chars().count();
        let p_err = if p_len == 0 {
            Some("Password wajib diisi".to_string())
        } else if p_len > 128 {
            Some("Password maksimal 128 karakter".to_string())
        } else {
            None
        };

        email_error.set(e_err.clone());
        password_error.set(p_err.clone());
        form_error.set(None);

        if e_err.is_some() || p_err.is_some() {
            return;
        }

        login_action.clear();
        login_action.dispatch((trimmed_email, raw_password));
    };

    view! {
        <Title text="Masuk — TaskFlow" />
        <div class="px-4 py-6 md:px-6 md:py-8">
            <div class="max-w-sm mx-auto mt-16 bg-white rounded-xl shadow-lg p-6 space-y-4">
                <div class="space-y-1">
                    <h1 class="text-2xl font-semibold text-slate-900">"Masuk ke TaskFlow"</h1>
                    <p class="text-sm text-slate-600">"Masuk untuk membuka daftar board Anda."</p>
                </div>

                <form class="space-y-4" novalidate on:submit=on_submit>
                    <div>
                        <label
                            for="login-email"
                            class="block text-sm font-medium text-slate-700 mb-1"
                        >
                            "Email"
                        </label>
                        <input
                            id="login-email"
                            name="email"
                            type="email"
                            autocomplete="email"
                            placeholder="nama@contoh.com"
                            class=move || auth_input_class(email_error.get().is_some())
                            prop:value=move || email.get()
                            on:input=move |ev| {
                                email.set(event_target_value(&ev));
                                email_error.set(None);
                                form_error.set(None);
                            }
                        />
                        <Show when=move || email_error.get().is_some()>
                            <p class="mt-1 text-xs text-danger-600">
                                {move || email_error.get().unwrap_or_default()}
                            </p>
                        </Show>
                    </div>

                    <div>
                        <label
                            for="login-password"
                            class="block text-sm font-medium text-slate-700 mb-1"
                        >
                            "Password"
                        </label>
                        <input
                            id="login-password"
                            name="password"
                            type="password"
                            autocomplete="current-password"
                            placeholder="Masukkan password"
                            class=move || auth_input_class(password_error.get().is_some())
                            prop:value=move || password.get()
                            on:input=move |ev| {
                                password.set(event_target_value(&ev));
                                password_error.set(None);
                                form_error.set(None);
                            }
                        />
                        <Show when=move || password_error.get().is_some()>
                            <p class="mt-1 text-xs text-danger-600">
                                {move || password_error.get().unwrap_or_default()}
                            </p>
                        </Show>
                    </div>

                    <button
                        type="submit"
                        class="w-full inline-flex items-center justify-center gap-2 rounded-md bg-primary-600 px-4 py-2 text-sm font-medium text-white hover:bg-primary-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
                        disabled=move || login_action.pending().get()
                    >
                        {move || {
                            if login_action.pending().get() {
                                "Menyimpan…"
                            } else {
                                "Masuk"
                            }
                        }}
                    </button>

                    <Show when=move || form_error.get().is_some()>
                        <p
                            role="alert"
                            class="rounded-md bg-danger-100 px-3 py-2 text-sm text-danger-700"
                        >
                            {move || form_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                </form>

                <p class="text-sm text-slate-600 text-center">
                    "Belum punya akun? "
                    <A
                        href="/register"
                        attr:class="font-medium text-primary-600 hover:text-primary-700 rounded-md focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
                    >
                        "Daftar"
                    </A>
                </p>
            </div>
        </div>
    }
}

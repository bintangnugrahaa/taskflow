use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    SsrMode,
    components::{ProtectedRoute, Redirect, Route, Router, Routes},
    path,
};

use crate::{
    components::{ToastContainer, ToastState},
    pages::{BoardPage, BoardsPage, LoginPage, NotFoundPage, RegisterPage},
    state::AuthState,
};

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="id">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <AutoReload options=options.clone() />
                <HydrationScripts options />
                <MetaTags />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    let auth = AuthState::new();
    let toast = ToastState::new();
    provide_context(auth);
    provide_context(toast);

    view! {
        <Stylesheet id="leptos" href="/pkg/taskflow.css" />
        <Title text="TaskFlow" />
        <ToastContainer />
        <Router>
            <main class="min-h-screen">
                <Routes fallback=NotFoundPage>
                    <Route path=path!("/") ssr=SsrMode::Async view=HomeRedirect />
                    <ProtectedRoute
                        path=path!("/login")
                        ssr=SsrMode::Async
                        condition=move || auth.is_authenticated().map(|logged_in| !logged_in)
                        redirect_path=|| "/boards"
                        fallback=LoadingPage
                        view=LoginPage
                    />
                    <ProtectedRoute
                        path=path!("/register")
                        ssr=SsrMode::Async
                        condition=move || auth.is_authenticated().map(|logged_in| !logged_in)
                        redirect_path=|| "/boards"
                        fallback=LoadingPage
                        view=RegisterPage
                    />
                    <ProtectedRoute
                        path=path!("/boards")
                        ssr=SsrMode::Async
                        condition=move || auth.is_authenticated()
                        redirect_path=|| "/login"
                        fallback=LoadingPage
                        view=BoardsPage
                    />
                    <ProtectedRoute
                        path=path!("/boards/:id")
                        ssr=SsrMode::Async
                        condition=move || auth.is_authenticated()
                        redirect_path=|| "/login"
                        fallback=LoadingPage
                        view=BoardPage
                    />
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn HomeRedirect() -> impl IntoView {
    let auth = expect_context::<AuthState>();

    view! {
        <Transition fallback=LoadingPage>
            {move || match auth.is_authenticated() {
                Some(true) => view! { <Redirect path="/boards" /> }.into_any(),
                Some(false) => view! { <Redirect path="/login" /> }.into_any(),
                None => LoadingPage().into_any(),
            }}
        </Transition>
    }
}

#[component]
fn LoadingPage() -> impl IntoView {
    view! {
        <div class="px-4 py-6 md:px-6 md:py-8">
            <p class="text-sm text-slate-500">"Memuat…"</p>
        </div>
    }
}

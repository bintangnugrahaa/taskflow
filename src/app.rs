use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    components::{Route, Router, Routes},
    path,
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

    view! {
        <Stylesheet id="leptos" href="/pkg/taskflow.css" />
        <Title text="TaskFlow" />
        <Router>
            <main>
                <Routes fallback=|| "Halaman tidak ditemukan.">
                    <Route path=path!("") view=HomePage />
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn HomePage() -> impl IntoView {
    let (count, set_count) = signal(0);

    view! {
        <div class="min-h-screen bg-slate-100 px-4 py-6 md:px-6 md:py-8">
            <div class="max-w-sm mx-auto rounded-lg bg-white p-6 shadow-xs border border-slate-200 space-y-4">
                <div class="flex items-center justify-between gap-2">
                    <h1 class="text-2xl font-semibold text-slate-900">"TaskFlow"</h1>
                    <span class="inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium bg-primary-100 text-primary-700">
                        "Owner"
                    </span>
                </div>
                <p class="text-sm text-slate-600">
                    "Contoh integrasi Tailwind CSS 4 pada TaskFlow."
                </p>
                <button
                    type="button"
                    class="inline-flex items-center justify-center gap-2 rounded-md bg-primary-600 px-4 py-2 text-sm font-medium text-white hover:bg-primary-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
                    on:click=move |_| *set_count.write() += 1
                >
                    "Klik: " {count}
                </button>
            </div>
        </div>
    }
}

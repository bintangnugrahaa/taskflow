use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::{components::A, hooks::use_params_map};

use crate::components::Navbar;

/// Placeholder page for `/boards/:id` until Fase 3 implements list and card views.
#[component]
pub fn BoardPage() -> impl IntoView {
    let params = use_params_map();
    let board_id = move || params.read().get("id").unwrap_or_default();

    view! {
        <Title text="Board — TaskFlow" />
        <Navbar />
        <div class="max-w-5xl mx-auto px-4 py-6 md:px-6 md:py-8 space-y-4">
            <div>
                <A
                    href="/boards"
                    attr:class="inline-flex items-center gap-1 text-sm font-medium text-primary-600 hover:text-primary-700 rounded-md focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
                >
                    "← Kembali ke daftar board"
                </A>
            </div>
            <h1 class="text-2xl font-semibold text-slate-900">"Board"</h1>
            <div class="rounded-lg border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500 space-y-2">
                <p>"Tampilan board, list, dan card akan tersedia pada langkah berikutnya."</p>
                <p class="text-xs text-slate-500">{move || format!("ID board: {}", board_id())}</p>
            </div>
        </div>
    }
}

use leptos::prelude::*;
use leptos_meta::Title;

use crate::components::Navbar;

/// Placeholder page for `/boards` until T-022 implements the board list and creation flow.
#[component]
pub fn BoardsPage() -> impl IntoView {
    view! {
        <Title text="Board Saya — TaskFlow" />
        <Navbar />
        <div class="max-w-5xl mx-auto px-4 py-6 md:px-6 md:py-8 space-y-4">
            <h1 class="text-2xl font-semibold text-slate-900">"Board Saya"</h1>
            <div class="rounded-lg border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
                "Daftar board akan tersedia pada langkah berikutnya."
            </div>
        </div>
    }
}

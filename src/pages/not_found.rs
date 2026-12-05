use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::components::A;

use crate::components::ButtonVariant;

/// Fallback 404 page for unmatched routes.
#[component]
pub fn NotFoundPage() -> impl IntoView {
    view! {
        <Title text="Halaman Tidak Ditemukan — TaskFlow" />
        <div class="px-4 py-6 md:px-6 md:py-8">
            <div class="max-w-sm mx-auto mt-16 bg-white rounded-xl shadow-lg p-6 space-y-4 text-center">
                <h1 class="text-2xl font-semibold text-slate-900">"404"</h1>
                <p class="text-sm text-slate-600">"Halaman tidak ditemukan."</p>
                <A href="/" attr:class=ButtonVariant::Primary.classes()>
                    "Kembali ke beranda"
                </A>
            </div>
        </div>
    }
}

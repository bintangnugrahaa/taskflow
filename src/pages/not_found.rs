use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::components::A;

/// Fallback 404 page for unmatched routes.
#[component]
pub fn NotFoundPage() -> impl IntoView {
    view! {
        <Title text="Halaman Tidak Ditemukan — TaskFlow" />
        <div class="px-4 py-6 md:px-6 md:py-8">
            <div class="max-w-sm mx-auto mt-16 bg-white rounded-xl shadow-lg p-6 space-y-4 text-center">
                <h1 class="text-2xl font-semibold text-slate-900">"404"</h1>
                <p class="text-sm text-slate-600">"Halaman tidak ditemukan."</p>
                <A
                    href="/"
                    attr:class="inline-flex items-center justify-center gap-2 rounded-md bg-primary-600 px-4 py-2 text-sm font-medium text-white hover:bg-primary-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
                >
                    "Kembali ke beranda"
                </A>
            </div>
        </div>
    }
}

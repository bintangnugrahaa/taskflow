use leptos::prelude::*;

/// Visual style for a toast notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
}

/// Single toast entry displayed in [`ToastContainer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastMessage {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
}

/// Shared client-side toast queue provided via context.
#[derive(Clone, Copy)]
pub struct ToastState {
    items: RwSignal<Vec<ToastMessage>>,
    next_id: RwSignal<u64>,
}

impl ToastState {
    /// Creates an empty toast queue.
    pub fn new() -> Self {
        Self {
            items: RwSignal::new(Vec::new()),
            next_id: RwSignal::new(0),
        }
    }

    /// Adds a toast notification and schedules automatic dismissal after 4 seconds on the client.
    pub fn show(&self, kind: ToastKind, text: impl Into<String>) {
        let mut id = 0;
        self.next_id.update(|counter| {
            *counter += 1;
            id = *counter;
        });

        let msg = ToastMessage {
            id,
            kind,
            text: text.into(),
        };
        self.items.update(|list| {
            list.push(msg);
            if list.len() > 5 {
                let overflow = list.len() - 5;
                list.drain(0..overflow);
            }
        });

        #[cfg(not(feature = "ssr"))]
        {
            let items = self.items;
            leptos::leptos_dom::helpers::set_timeout(
                move || {
                    items.try_update(|list| {
                        list.retain(|item| item.id != id);
                    });
                },
                std::time::Duration::from_secs(4),
            );
        }
    }

    /// Shows a success toast.
    pub fn show_success(&self, text: impl Into<String>) {
        self.show(ToastKind::Success, text);
    }

    /// Shows an error toast.
    pub fn show_error(&self, text: impl Into<String>) {
        self.show(ToastKind::Error, text);
    }

    /// Formats a `ServerFnError` (without `"KODE:"` prefix) and shows it as an error toast.
    pub fn show_server_error(&self, err: &ServerFnError) {
        self.show_error(parse_server_error(err));
    }

    /// Dismisses a toast immediately by ID.
    pub fn dismiss(&self, id: u64) {
        self.items.update(|list| {
            list.retain(|item| item.id != id);
        });
    }
}

impl Default for ToastState {
    fn default() -> Self {
        Self::new()
    }
}

/// Extracts a user-friendly Indonesian message from `ServerFnError`, stripping `"KODE: "` prefixes.
pub fn parse_server_error(err: &ServerFnError) -> String {
    match err {
        ServerFnError::ServerError(msg) => strip_error_code_prefix(msg),
        ServerFnError::Request(_) | ServerFnError::Response(_) => {
            "Gagal terhubung ke server. Silakan coba lagi.".to_string()
        }
        _ => "Terjadi kesalahan saat memproses permintaan.".to_string(),
    }
}

fn strip_error_code_prefix(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((code, rest)) = trimmed.split_once(": ") {
        let is_error_code =
            !code.is_empty() && code.bytes().all(|b| b.is_ascii_uppercase() || b == b'_');
        if is_error_code {
            let clean = rest.trim();
            if !clean.is_empty() {
                return clean.to_string();
            }
        }
    }
    if trimmed.is_empty() {
        "Terjadi kesalahan pada server.".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Renders active toast notifications at the top-right corner of the viewport.
#[component]
pub fn ToastContainer() -> impl IntoView {
    let toast = expect_context::<ToastState>();
    let items = toast.items;

    view! {
        <div
            class="fixed top-4 right-4 z-50 space-y-2 max-w-sm"
            aria-live="polite"
            aria-atomic="true"
        >
            <For
                each=move || items.get()
                key=|item| item.id
                children=move |item| {
                    let accent_class = match item.kind {
                        ToastKind::Success => "border-l-success-600",
                        ToastKind::Error => "border-l-danger-600",
                    };
                    let item_id = item.id;
                    view! {
                        <div
                            role="status"
                            class=format!(
                                "rounded-lg bg-white shadow-lg border border-slate-200 border-l-4 {accent_class} px-4 py-3 text-sm text-slate-900 flex items-start justify-between gap-2"
                            )
                        >
                            <span>{item.text}</span>
                            <button
                                type="button"
                                aria-label="Tutup notifikasi"
                                class="rounded-md p-2 text-slate-500 hover:bg-slate-100 hover:text-slate-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
                                on:click=move |_| toast.dismiss(item_id)
                            >
                                "✕"
                            </button>
                        </div>
                    }
                }
            />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use leptos::prelude::ServerFnError;

    use super::parse_server_error;

    #[test]
    fn strips_known_server_error_code_prefixes() {
        let cases = [
            (
                "UNAUTHENTICATED: Email atau password salah",
                "Email atau password salah",
            ),
            (
                "FORBIDDEN: Anda tidak memiliki izin untuk aksi ini",
                "Anda tidak memiliki izin untuk aksi ini",
            ),
            ("NOT_FOUND: Data tidak ditemukan", "Data tidak ditemukan"),
            (
                "VALIDATION: Format email tidak valid",
                "Format email tidak valid",
            ),
            ("CONFLICT: Email sudah terdaftar", "Email sudah terdaftar"),
            (
                "INTERNAL: Terjadi kesalahan pada server",
                "Terjadi kesalahan pada server",
            ),
        ];

        for (raw, expected) in cases {
            let err = ServerFnError::ServerError(raw.to_string());
            assert_eq!(parse_server_error(&err), expected);
        }
    }

    #[test]
    fn preserves_plain_server_error_and_maps_transport_errors() {
        let plain = ServerFnError::ServerError("Pesan langsung: tetap utuh".to_string());
        assert_eq!(parse_server_error(&plain), "Pesan langsung: tetap utuh");

        let network = ServerFnError::Request("connection refused".to_string());
        assert_eq!(
            parse_server_error(&network),
            "Gagal terhubung ke server. Silakan coba lagi."
        );

        let deser = ServerFnError::Deserialization("bad json".to_string());
        assert_eq!(
            parse_server_error(&deser),
            "Terjadi kesalahan saat memproses permintaan."
        );
    }
}

use chrono::{DateTime, Datelike, Utc};
use leptos::{ev::SubmitEvent, prelude::*};
use leptos_meta::Title;
use leptos_router::components::A;

use crate::{
    api::boards::{CreateBoard, list_boards},
    components::{Button, ButtonVariant, Modal, Navbar, RoleBadge, ToastState, parse_server_error},
    models::BoardSummary,
    pages::input_class,
    state::AuthState,
};

const INDONESIAN_SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Normalized values produced by validating the Create Board form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardFormValues {
    pub name: String,
    pub description: Option<String>,
}

/// Per-field validation messages for the Create Board form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardFormErrors {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Validates board creation inputs (`name` 1–60 chars, optional `description` max 500 chars).
pub fn validate_board_form(
    raw_name: &str,
    raw_description: &str,
) -> Result<BoardFormValues, BoardFormErrors> {
    let trimmed_name = raw_name.trim().to_string();
    let trimmed_desc = raw_description.trim().to_string();

    let name_len = trimmed_name.chars().count();
    let name_err = if name_len == 0 {
        Some("Nama board wajib diisi".to_string())
    } else if name_len > 60 {
        Some("Nama board maksimal 60 karakter".to_string())
    } else {
        None
    };

    let desc_len = trimmed_desc.chars().count();
    let desc_err = if desc_len > 500 {
        Some("Deskripsi board maksimal 500 karakter".to_string())
    } else {
        None
    };

    if name_err.is_some() || desc_err.is_some() {
        Err(BoardFormErrors {
            name: name_err,
            description: desc_err,
        })
    } else {
        let opt_desc = (!trimmed_desc.is_empty()).then_some(trimmed_desc);
        Ok(BoardFormValues {
            name: trimmed_name,
            description: opt_desc,
        })
    }
}

/// Formats a UTC timestamp as `"3 Des 2026"` per `DESIGN.md` §8.
pub fn format_short_date(dt: DateTime<Utc>) -> String {
    let month_idx = dt.month0() as usize;
    let month = INDONESIAN_SHORT_MONTHS
        .get(month_idx)
        .copied()
        .unwrap_or("");
    format!("{} {} {}", dt.day(), month, dt.year())
}

/// Formats member count for board summary cards.
pub fn format_member_count(count: i64) -> String {
    format!("{count} anggota")
}

/// Authenticated `/boards` page listing user's boards and providing a modal to create new boards.
#[component]
pub fn BoardsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let toast = expect_context::<ToastState>();

    let boards_res = Resource::new(|| (), |_| async move { list_boards().await });
    let create_action = ServerAction::<CreateBoard>::new();

    let modal_open = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let name_error = RwSignal::new(None::<String>);
    let description_error = RwSignal::new(None::<String>);

    let open_modal = move || {
        name.set(String::new());
        description.set(String::new());
        name_error.set(None);
        description_error.set(None);
        modal_open.set(true);
    };

    let close_modal = Callback::new(move |()| {
        if create_action.pending().get_untracked() {
            return;
        }
        modal_open.set(false);
    });

    Effect::new(move |_| {
        if let Some(Err(ServerFnError::ServerError(msg))) = boards_res.get()
            && msg.starts_with("UNAUTHENTICATED:")
        {
            auth.set_user(None);
        }
    });

    Effect::new(move |_| {
        if let Some(result) = create_action.value().get() {
            create_action.clear();
            match result {
                Ok(board) => {
                    modal_open.set(false);
                    name.set(String::new());
                    description.set(String::new());
                    name_error.set(None);
                    description_error.set(None);
                    toast.show_success(format!("Board \"{}\" berhasil dibuat", board.name));
                    boards_res.refetch();
                }
                Err(err) => {
                    if let ServerFnError::ServerError(ref msg) = err
                        && msg.starts_with("UNAUTHENTICATED:")
                    {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        if create_action.pending().get_untracked() {
            return;
        }

        let raw_name = name.get_untracked();
        let raw_desc = description.get_untracked();

        match validate_board_form(&raw_name, &raw_desc) {
            Ok(values) => {
                name_error.set(None);
                description_error.set(None);
                create_action.clear();
                create_action.dispatch(CreateBoard {
                    name: values.name,
                    description: values.description,
                });
            }
            Err(errors) => {
                name_error.set(errors.name);
                description_error.set(errors.description);
            }
        }
    };

    view! {
        <Title text="Board Saya — TaskFlow" />
        <Navbar />
        <div class="max-w-5xl mx-auto px-4 py-6 md:px-6 md:py-8 space-y-4">
            <div class="flex items-center justify-between gap-4">
                <h1 class="text-2xl font-semibold text-slate-900">"Board Saya"</h1>
                <Button on_click=move |_| open_modal()>
                    "Buat Board"
                </Button>
            </div>

            <Transition fallback=BoardsLoading>
                {move || {
                    boards_res.get().map(|result| match result {
                        Ok(boards) if boards.is_empty() => view! {
                            <div class="rounded-lg border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500 space-y-4">
                                <p>"Belum ada board. Buat board pertama Anda untuk mulai mengatur tugas."</p>
                                <Button on_click=move |_| open_modal()>
                                    "Buat Board"
                                </Button>
                            </div>
                        }.into_any(),
                        Ok(boards) => view! {
                            <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                                <For
                                    each=move || boards.clone()
                                    key=|b| (
                                        b.id,
                                        b.name.clone(),
                                        b.description.clone(),
                                        b.my_role.clone(),
                                        b.member_count,
                                    )
                                    children=move |board| view! { <BoardCard board=board /> }
                                />
                            </div>
                        }.into_any(),
                        Err(err) => {
                            let msg = parse_server_error(&err);
                            view! {
                                <div class="rounded-lg bg-white p-6 shadow-xs border border-slate-200 space-y-4">
                                    <p
                                        role="alert"
                                        class="rounded-md bg-danger-100 px-3 py-2 text-sm text-danger-700"
                                    >
                                        {msg}
                                    </p>
                                    <Button
                                        variant=ButtonVariant::Secondary
                                        on_click=move |_| boards_res.refetch()
                                    >
                                        "Muat ulang"
                                    </Button>
                                </div>
                            }.into_any()
                        }
                    })
                }}
            </Transition>
        </div>

        <Modal open=modal_open title="Buat Board" on_close=close_modal max_width="max-w-lg">
            <form class="space-y-4" novalidate on:submit=on_submit>
                <div>
                    <label
                        for="board-name"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Nama board"
                    </label>
                    <input
                        id="board-name"
                        name="name"
                        type="text"
                        placeholder="Mis. Proyek TaskFlow"
                        class=move || input_class(name_error.get().is_some())
                        prop:value=move || name.get()
                        on:input=move |ev| {
                            name.set(event_target_value(&ev));
                            name_error.set(None);
                        }
                    />
                    <Show when=move || name_error.get().is_some()>
                        <p class="mt-1 text-xs text-danger-600">
                            {move || name_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                </div>

                <div>
                    <label
                        for="board-description"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Deskripsi (opsional)"
                    </label>
                    <textarea
                        id="board-description"
                        name="description"
                        rows="3"
                        placeholder="Catatan singkat tentang board ini"
                        class=move || input_class(description_error.get().is_some())
                        prop:value=move || description.get()
                        on:input=move |ev| {
                            description.set(event_target_value(&ev));
                            description_error.set(None);
                        }
                    />
                    <Show when=move || description_error.get().is_some()>
                        <p class="mt-1 text-xs text-danger-600">
                            {move || description_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                </div>

                <div class="flex items-center justify-end gap-2">
                    <Button
                        variant=ButtonVariant::Secondary
                        disabled=move || create_action.pending().get()
                        on_click=move |_| close_modal.run(())
                    >
                        "Batal"
                    </Button>
                    <Button
                        button_type="submit"
                        disabled=move || create_action.pending().get()
                    >
                        {move || {
                            if create_action.pending().get() {
                                "Menyimpan…"
                            } else {
                                "Buat Board"
                            }
                        }}
                    </Button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn BoardsLoading() -> impl IntoView {
    view! {
        <div class="space-y-4" aria-busy="true">
            <p class="text-sm text-slate-500">"Memuat…"</p>
            <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <div class="animate-pulse rounded-lg bg-slate-200 h-20"></div>
                <div class="animate-pulse rounded-lg bg-slate-200 h-20"></div>
                <div class="animate-pulse rounded-lg bg-slate-200 h-20"></div>
            </div>
        </div>
    }
}

#[component]
fn BoardCard(board: BoardSummary) -> impl IntoView {
    let href = format!("/boards/{}", board.id);
    let member_text = format_member_count(board.member_count);
    let date_text = format_short_date(board.created_at);

    view! {
        <A
            href=href
            attr:class="flex flex-col justify-between gap-4 rounded-lg bg-white p-6 shadow-xs border border-slate-200 hover:border-slate-300 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
        >
            <div class="space-y-2">
                <div class="flex items-start justify-between gap-2">
                    <h2 class="text-lg font-semibold text-slate-900 min-w-0 wrap-break-word">
                        {board.name}
                    </h2>
                    <RoleBadge role=board.my_role />
                </div>
                {board.description.map(|desc| {
                    view! {
                        <p class="text-sm text-slate-600 line-clamp-2 wrap-break-word">{desc}</p>
                    }
                })}
            </div>
            <div class="flex items-center justify-between gap-2 text-xs text-slate-500">
                <span>{member_text}</span>
                <span>{date_text}</span>
            </div>
        </A>
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::{
        BoardFormErrors, BoardFormValues, format_member_count, format_short_date,
        validate_board_form,
    };

    #[test]
    fn validate_board_form_accepts_valid_inputs_and_normalizes_blank_description() {
        assert_eq!(
            validate_board_form("  Proyek Q1  ", "   \n "),
            Ok(BoardFormValues {
                name: "Proyek Q1".to_string(),
                description: None,
            })
        );
        assert_eq!(
            validate_board_form("Board", "  Catatan  "),
            Ok(BoardFormValues {
                name: "Board".to_string(),
                description: Some("Catatan".to_string()),
            })
        );

        let max_name = "á".repeat(60);
        let max_desc = "é".repeat(500);
        assert_eq!(
            validate_board_form(&max_name, &max_desc),
            Ok(BoardFormValues {
                name: max_name,
                description: Some(max_desc),
            })
        );
    }

    #[test]
    fn validate_board_form_rejects_empty_or_oversized_fields() {
        assert_eq!(
            validate_board_form("   ", ""),
            Err(BoardFormErrors {
                name: Some("Nama board wajib diisi".to_string()),
                description: None,
            })
        );

        let too_long_name = "a".repeat(61);
        let too_long_desc = "b".repeat(501);
        assert_eq!(
            validate_board_form(&too_long_name, &too_long_desc),
            Err(BoardFormErrors {
                name: Some("Nama board maksimal 60 karakter".to_string()),
                description: Some("Deskripsi board maksimal 500 karakter".to_string()),
            })
        );
    }

    #[test]
    fn formats_indonesian_short_dates_and_member_counts() {
        let dec = Utc.with_ymd_and_hms(2026, 12, 3, 8, 15, 0).unwrap();
        assert_eq!(format_short_date(dec), "3 Des 2026");

        let may = Utc.with_ymd_and_hms(2026, 5, 14, 0, 0, 0).unwrap();
        assert_eq!(format_short_date(may), "14 Mei 2026");

        let aug = Utc.with_ymd_and_hms(2026, 8, 17, 23, 59, 59).unwrap();
        assert_eq!(format_short_date(aug), "17 Agu 2026");

        let oct = Utc.with_ymd_and_hms(2026, 10, 1, 12, 0, 0).unwrap();
        assert_eq!(format_short_date(oct), "1 Okt 2026");

        assert_eq!(format_member_count(1), "1 anggota");
        assert_eq!(format_member_count(5), "5 anggota");
    }
}

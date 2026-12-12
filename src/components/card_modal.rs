use leptos::{ev::SubmitEvent, prelude::*};
use uuid::Uuid;

use crate::{
    components::{
        Button, ButtonVariant, Modal,
        board_column::{can_edit_board_content, validate_card_title},
        card_item::user_initials,
        format_short_date, input_class, parse_server_error, select_target_value,
        textarea_target_value,
    },
    models::{CardDetail, MemberDto},
};

const ASSIGNEE_SELECT_CLASS: &str = "block w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 focus:border-primary-500 focus:ring-2 focus:ring-primary-500 focus:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed";

/// Validated values produced by the card edit form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUpdateFormValues {
    pub title: String,
    pub description: String,
}

/// Per-field validation messages for the card edit form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUpdateFormErrors {
    pub title: Option<String>,
    pub description: Option<String>,
}

/// Validates and trims a card description (`0–5000` characters).
pub fn validate_card_description(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_string();
    if trimmed.chars().count() > 5000 {
        Err("Deskripsi card maksimal 5000 karakter".to_string())
    } else {
        Ok(trimmed)
    }
}

/// Validates card title (`1–120` chars) and description (`0–5000` chars).
pub fn validate_card_update_form(
    raw_title: &str,
    raw_description: &str,
) -> Result<CardUpdateFormValues, CardUpdateFormErrors> {
    let title_res = validate_card_title(raw_title);
    let desc_res = validate_card_description(raw_description);

    match (title_res, desc_res) {
        (Ok(title), Ok(description)) => Ok(CardUpdateFormValues { title, description }),
        (title_res, desc_res) => Err(CardUpdateFormErrors {
            title: title_res.err(),
            description: desc_res.err(),
        }),
    }
}

/// Filters board members down to roles eligible to be assigned a card (`"owner"` or `"member"`).
pub fn assignable_members(members: &[MemberDto]) -> Vec<MemberDto> {
    members
        .iter()
        .filter(|member| matches!(member.role.as_str(), "owner" | "member"))
        .cloned()
        .collect()
}

/// Parses an `<option>` value from the assignee selector (`""` maps to `None`).
pub fn parse_assignee_selection(raw: &str) -> Option<Uuid> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Uuid::parse_str(trimmed).ok()
    }
}

/// Builds the `window.confirm` message shown before permanently deleting a card.
pub fn delete_card_confirm_message(card_title: &str) -> String {
    format!(
        "Hapus card \"{card_title}\" secara permanen? Semua komentar di dalamnya akan ikut terhapus."
    )
}

/// Fetched card detail result keyed by `(card_id, open_nonce)` to discard stale loads.
pub type CardFetchState = ((Uuid, u64), Result<CardDetail, ServerFnError>);

/// Modal dialog displaying card details, explicit title/description edit, assignee picker, and delete action.
#[component]
pub fn CardModal(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] card_id: Signal<Option<Uuid>>,
    #[prop(into)] open_nonce: Signal<u64>,
    #[prop(into)] save_nonce: Signal<u64>,
    #[prop(into)] assignee_sync_nonce: Signal<u64>,
    #[prop(into)] card_state: Signal<Option<CardFetchState>>,
    #[prop(into)] my_role: Signal<String>,
    #[prop(into)] members: Signal<Vec<MemberDto>>,
    #[prop(into)] save_pending: Signal<bool>,
    #[prop(into)] assign_pending: Signal<bool>,
    #[prop(into)] delete_pending: Signal<bool>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_retry: Callback<()>,
    #[prop(into)] on_save: Callback<(Uuid, String, String)>,
    #[prop(into)] on_assign: Callback<(Uuid, Option<Uuid>)>,
    #[prop(into)] on_delete: Callback<Uuid>,
) -> impl IntoView {
    let loaded_card = Memo::new(move |_| {
        let expected_id = card_id.get()?;
        let expected_nonce = open_nonce.get();
        card_state.with(|state| match state {
            Some(((fetched_id, fetched_nonce), Ok(detail)))
                if *fetched_id == expected_id && *fetched_nonce == expected_nonce =>
            {
                Some(detail.clone())
            }
            _ => None,
        })
    });

    let load_error = Memo::new(move |_| {
        let expected_id = card_id.get()?;
        let expected_nonce = open_nonce.get();
        card_state.with(|state| match state {
            Some(((fetched_id, fetched_nonce), Err(err)))
                if *fetched_id == expected_id && *fetched_nonce == expected_nonce =>
            {
                Some(parse_server_error(err))
            }
            _ => None,
        })
    });

    let is_loaded = Memo::new(move |_| loaded_card.with(Option::is_some));

    let title = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let title_error = RwSignal::new(None::<String>);
    let description_error = RwSignal::new(None::<String>);
    let last_synced = RwSignal::new(None::<(Uuid, u64, u64)>);

    Effect::new(move |_| {
        if !open.get() {
            last_synced.set(None);
            title.set(String::new());
            description.set(String::new());
            title_error.set(None);
            description_error.set(None);
            return;
        }

        if let Some(detail) = loaded_card.get() {
            let sync_key = (detail.id, open_nonce.get(), save_nonce.get());
            if last_synced.get_untracked() != Some(sync_key) {
                title.set(detail.title);
                description.set(detail.description);
                title_error.set(None);
                description_error.set(None);
                last_synced.set(Some(sync_key));
            }
        }
    });

    view! {
        <Modal open=open title="Detail Card" on_close=on_close max_width="max-w-2xl">
            {move || {
                if let Some(err_msg) = load_error.get() {
                    view! {
                        <div class="space-y-4">
                            <p
                                role="alert"
                                class="rounded-md bg-danger-100 px-3 py-2 text-sm text-danger-700"
                            >
                                {err_msg}
                            </p>
                            <div class="flex items-center justify-end gap-2">
                                <Button
                                    variant=ButtonVariant::Secondary
                                    on_click=move |_| on_close.run(())
                                >
                                    "Tutup"
                                </Button>
                                <Button on_click=move |_| on_retry.run(())>
                                    "Muat ulang"
                                </Button>
                            </div>
                        </div>
                    }
                    .into_any()
                } else if is_loaded.get() {
                    view! {
                        <CardDetailBody
                            loaded_card=loaded_card
                            my_role=my_role
                            members=members
                            title=title
                            description=description
                            title_error=title_error
                            description_error=description_error
                            assignee_sync_nonce=assignee_sync_nonce
                            save_pending=save_pending
                            assign_pending=assign_pending
                            delete_pending=delete_pending
                            on_save=on_save
                            on_assign=on_assign
                            on_delete=on_delete
                        />
                    }
                    .into_any()
                } else {
                    view! {
                        <div class="space-y-4" aria-busy="true">
                            <p class="text-sm text-slate-500">"Memuat…"</p>
                            <div class="animate-pulse rounded-lg bg-slate-200 h-20"></div>
                        </div>
                    }
                    .into_any()
                }
            }}
        </Modal>
    }
}

#[component]
fn CardDetailBody(
    loaded_card: Memo<Option<CardDetail>>,
    my_role: Signal<String>,
    members: Signal<Vec<MemberDto>>,
    title: RwSignal<String>,
    description: RwSignal<String>,
    title_error: RwSignal<Option<String>>,
    description_error: RwSignal<Option<String>>,
    assignee_sync_nonce: Signal<u64>,
    save_pending: Signal<bool>,
    assign_pending: Signal<bool>,
    delete_pending: Signal<bool>,
    on_save: Callback<(Uuid, String, String)>,
    on_assign: Callback<(Uuid, Option<Uuid>)>,
    on_delete: Callback<Uuid>,
) -> impl IntoView {
    let can_edit = move || can_edit_board_content(&my_role.get());
    let save_or_delete_pending = move || save_pending.get() || delete_pending.get();
    let assign_or_delete_pending = move || assign_pending.get() || delete_pending.get();
    let any_mutation_pending =
        move || save_pending.get() || assign_pending.get() || delete_pending.get();

    let selected_assignee_id = move || {
        let _ = assignee_sync_nonce.get();
        loaded_card
            .get()
            .and_then(|card| card.assignee.map(|a| a.id.to_string()))
            .unwrap_or_default()
    };

    let meta_text = move || {
        loaded_card
            .get()
            .map(|card| {
                format!(
                    "Dibuat oleh {} • Diperbarui {}",
                    card.created_by.name,
                    format_short_date(card.updated_at)
                )
            })
            .unwrap_or_default()
    };

    let on_submit_update = move |ev: SubmitEvent| {
        ev.prevent_default();
        if save_pending.get_untracked() || delete_pending.get_untracked() {
            return;
        }
        let Some(detail) = loaded_card.get_untracked() else {
            return;
        };

        let raw_title = title.get_untracked();
        let raw_desc = description.get_untracked();
        match validate_card_update_form(&raw_title, &raw_desc) {
            Ok(values) => {
                title_error.set(None);
                description_error.set(None);
                on_save.run((detail.id, values.title, values.description));
            }
            Err(errors) => {
                title_error.set(errors.title);
                description_error.set(errors.description);
            }
        }
    };

    view! {
        <Show
            when=can_edit
            fallback=move || {
                view! {
                    <CardReadOnlyBody loaded_card=loaded_card meta_text=meta_text />
                }
            }
        >
            <div class="space-y-4">
                <form class="space-y-4" novalidate on:submit=on_submit_update>
                    <div>
                        <label
                            for="card-title"
                            class="block text-sm font-medium text-slate-700 mb-1"
                        >
                            "Judul card"
                        </label>
                        <input
                            id="card-title"
                            name="title"
                            type="text"
                            placeholder="Masukkan judul card"
                            class=move || input_class(title_error.get().is_some())
                            prop:value=move || title.get()
                            on:input=move |ev| {
                                title.set(event_target_value(&ev));
                                title_error.set(None);
                            }
                        />
                        <Show when=move || title_error.get().is_some()>
                            <p class="mt-1 text-xs text-danger-600">
                                {move || title_error.get().unwrap_or_default()}
                            </p>
                        </Show>
                    </div>

                    <div>
                        <label
                            for="card-description"
                            class="block text-sm font-medium text-slate-700 mb-1"
                        >
                            "Deskripsi (opsional)"
                        </label>
                        <textarea
                            id="card-description"
                            name="description"
                            rows="4"
                            placeholder="Tambahkan deskripsi card…"
                            class=move || input_class(description_error.get().is_some())
                            prop:value=move || description.get()
                            on:input=move |ev| {
                                if let Some(val) = textarea_target_value(&ev) {
                                    description.set(val);
                                    description_error.set(None);
                                }
                            }
                        />
                        <Show when=move || description_error.get().is_some()>
                            <p class="mt-1 text-xs text-danger-600">
                                {move || description_error.get().unwrap_or_default()}
                            </p>
                        </Show>
                    </div>

                    <div class="flex items-center justify-end gap-2">
                        <Button button_type="submit" disabled=save_or_delete_pending>
                            {move || {
                                if save_pending.get() {
                                    "Menyimpan…"
                                } else {
                                    "Simpan"
                                }
                            }}
                        </Button>
                    </div>
                </form>

                <div>
                    <label
                        for="card-assignee"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Assignee"
                    </label>
                    <select
                        id="card-assignee"
                        name="assignee_id"
                        class=ASSIGNEE_SELECT_CLASS
                        disabled=assign_or_delete_pending
                        prop:value=selected_assignee_id
                        on:change=move |ev| {
                            if assign_pending.get_untracked() || delete_pending.get_untracked() {
                                return;
                            }
                            let Some(detail) = loaded_card.get_untracked() else {
                                return;
                            };
                            let Some(raw) = select_target_value(&ev) else {
                                return;
                            };
                            let trimmed = raw.trim();
                            let next_assignee = if trimmed.is_empty() {
                                None
                            } else {
                                let Some(parsed) = parse_assignee_selection(trimmed) else {
                                    return;
                                };
                                let allowed = assignable_members(&members.get_untracked())
                                    .into_iter()
                                    .any(|m| m.user_id == parsed);
                                if !allowed {
                                    return;
                                }
                                Some(parsed)
                            };
                            if detail.assignee.map(|a| a.id) != next_assignee {
                                on_assign.run((detail.id, next_assignee));
                            }
                        }
                    >
                        <option value="" selected=move || selected_assignee_id().is_empty()>
                            "Belum ditugaskan"
                        </option>
                        <For
                            each=move || assignable_members(&members.get())
                            key=|m| (m.user_id, m.name.clone(), m.role.clone())
                            children=move |member| {
                                let id_str = member.user_id.to_string();
                                let id_cmp = id_str.clone();
                                view! {
                                    <option
                                        value=id_str
                                        selected=move || selected_assignee_id() == id_cmp
                                    >
                                        {member.name}
                                    </option>
                                }
                            }
                        />
                    </select>
                    <Show when=move || assign_pending.get()>
                        <p class="mt-1 text-xs text-slate-500">"Menyimpan penugasan…"</p>
                    </Show>
                </div>

                // TODO(T-041): render comment section here
                <hr class="border-slate-200" />

                <div class="flex flex-wrap items-center justify-between gap-2">
                    <p class="text-xs text-slate-500">{meta_text}</p>
                    <Button
                        variant=ButtonVariant::Danger
                        disabled=any_mutation_pending
                        on_click=move |_| {
                            if save_pending.get_untracked()
                                || assign_pending.get_untracked()
                                || delete_pending.get_untracked()
                            {
                                return;
                            }
                            let Some(detail) = loaded_card.get_untracked() else {
                                return;
                            };
                            let msg = delete_card_confirm_message(&detail.title);
                            if window().confirm_with_message(&msg).unwrap_or(false) {
                                on_delete.run(detail.id);
                            }
                        }
                    >
                        {move || {
                            if delete_pending.get() {
                                "Menghapus…"
                            } else {
                                "Hapus card"
                            }
                        }}
                    </Button>
                </div>
            </div>
        </Show>
    }
    .into_any()
}

#[component]
fn CardReadOnlyBody<F>(loaded_card: Memo<Option<CardDetail>>, meta_text: F) -> impl IntoView
where
    F: Fn() -> String + Send + Sync + 'static,
{
    view! {
        <div class="space-y-4">
            <div>
                <p class="text-sm font-medium text-slate-700 mb-1">"Judul card"</p>
                <p class="text-lg font-semibold text-slate-900 wrap-break-word">
                    {move || loaded_card.get().map(|c| c.title).unwrap_or_default()}
                </p>
            </div>

            <div>
                <p class="text-sm font-medium text-slate-700 mb-1">"Deskripsi"</p>
                {move || {
                    let desc = loaded_card
                        .get()
                        .map(|c| c.description)
                        .unwrap_or_default();
                    if desc.trim().is_empty() {
                        view! {
                            <p class="text-sm text-slate-500">"Belum ada deskripsi."</p>
                        }
                        .into_any()
                    } else {
                        view! {
                            <p class="text-sm text-slate-700 whitespace-pre-wrap wrap-break-word">
                                {desc}
                            </p>
                        }
                        .into_any()
                    }
                }}
            </div>

            <div>
                <p class="text-sm font-medium text-slate-700 mb-1">"Assignee"</p>
                {move || {
                    match loaded_card.get().and_then(|c| c.assignee) {
                        Some(assignee) => {
                            let initials = user_initials(&assignee.name);
                            view! {
                                <div class="flex items-center gap-2">
                                    <span
                                        class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-primary-100 text-xs font-medium text-primary-700 shrink-0"
                                        aria-hidden="true"
                                    >
                                        {initials}
                                    </span>
                                    <span class="text-sm text-slate-700 wrap-break-word">
                                        {assignee.name}
                                    </span>
                                </div>
                            }
                            .into_any()
                        }
                        None => view! {
                            <p class="text-sm text-slate-500">"Belum ditugaskan"</p>
                        }
                        .into_any(),
                    }
                }}
            </div>

            // TODO(T-041): render comment section here
            <hr class="border-slate-200" />

            <p class="text-xs text-slate-500">{meta_text}</p>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{
        CardUpdateFormErrors, CardUpdateFormValues, assignable_members,
        delete_card_confirm_message, parse_assignee_selection, validate_card_description,
        validate_card_update_form,
    };
    use crate::models::MemberDto;

    fn member(id: u128, name: &str, role: &str) -> MemberDto {
        MemberDto {
            user_id: Uuid::from_u128(id),
            name: name.to_string(),
            email: format!("{name}@example.com"),
            role: role.to_string(),
        }
    }

    #[test]
    fn validates_card_update_form_boundaries_and_trims_inputs() {
        assert_eq!(
            validate_card_update_form("  Buat modal card  ", "  Deskripsi singkat \n "),
            Ok(CardUpdateFormValues {
                title: "Buat modal card".to_string(),
                description: "Deskripsi singkat".to_string(),
            })
        );

        assert_eq!(
            validate_card_update_form("Judul", "   \t\n  "),
            Ok(CardUpdateFormValues {
                title: "Judul".to_string(),
                description: String::new(),
            })
        );

        let max_title = "á".repeat(120);
        let max_desc = "é".repeat(5000);
        assert_eq!(
            validate_card_update_form(&max_title, &max_desc),
            Ok(CardUpdateFormValues {
                title: max_title,
                description: max_desc,
            })
        );
    }

    #[test]
    fn rejects_empty_or_oversized_card_title_and_description() {
        assert_eq!(
            validate_card_update_form("   ", "ok"),
            Err(CardUpdateFormErrors {
                title: Some("Judul card wajib diisi".to_string()),
                description: None,
            })
        );

        assert_eq!(
            validate_card_update_form(&"a".repeat(121), &"b".repeat(5001)),
            Err(CardUpdateFormErrors {
                title: Some("Judul card maksimal 120 karakter".to_string()),
                description: Some("Deskripsi card maksimal 5000 karakter".to_string()),
            })
        );

        assert_eq!(validate_card_description(""), Ok(String::new()));
        assert_eq!(
            validate_card_description(&"x".repeat(5001)),
            Err("Deskripsi card maksimal 5000 karakter".to_string())
        );
    }

    #[test]
    fn filters_assignable_members_to_owner_and_member_only() {
        let members = vec![
            member(1, "Ani", "owner"),
            member(2, "Budi", "member"),
            member(3, "Citra", "viewer"),
            member(4, "Dedi", "unknown"),
        ];

        let eligible = assignable_members(&members);
        assert_eq!(eligible.len(), 2);
        assert_eq!(eligible[0].user_id, Uuid::from_u128(1));
        assert_eq!(eligible[1].user_id, Uuid::from_u128(2));
    }

    #[test]
    fn parses_assignee_selection_and_builds_delete_confirm_message() {
        let uid = Uuid::from_u128(42);
        assert_eq!(parse_assignee_selection(""), None);
        assert_eq!(parse_assignee_selection("   "), None);
        assert_eq!(parse_assignee_selection("not-a-uuid"), None);
        assert_eq!(parse_assignee_selection(&uid.to_string()), Some(uid));
        assert_eq!(parse_assignee_selection(&format!("  {uid}  ")), Some(uid));

        let msg = delete_card_confirm_message("Integrasi API");
        assert!(msg.contains("Integrasi API"));
        assert!(msg.contains("Hapus card"));
    }
}

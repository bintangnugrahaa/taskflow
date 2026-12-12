use leptos::{
    ev::{KeyboardEvent, SubmitEvent},
    html,
    prelude::*,
};
use uuid::Uuid;

use crate::{
    components::{Button, ButtonVariant, CardItem, input_class},
    models::BoardList,
};

/// Default position increment between adjacent lists or cards per `ARCHITECTURE.md` §5.4.
pub const POSITION_STEP: f64 = 1024.0;

/// Computes the position for an item appended to a list or board (`last + 1024`, or `1024` if empty).
pub fn next_append_position(last_position: Option<f64>) -> f64 {
    last_position
        .filter(|pos| pos.is_finite())
        .map_or(POSITION_STEP, |last| last + POSITION_STEP)
}

/// Returns `true` when the active user can create/rename lists and create cards (`"owner"` or `"member"`).
pub fn can_edit_board_content(my_role: &str) -> bool {
    matches!(my_role, "owner" | "member")
}

/// Returns `true` when the active user can delete a list (`"owner"` only).
pub fn can_delete_list(my_role: &str) -> bool {
    my_role == "owner"
}

/// Validates and trims a list name (`1–50` characters).
pub fn validate_list_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_string();
    let len = trimmed.chars().count();
    if len == 0 {
        Err("Nama list wajib diisi".to_string())
    } else if len > 50 {
        Err("Nama list maksimal 50 karakter".to_string())
    } else {
        Ok(trimmed)
    }
}

/// Validates and trims a card title (`1–120` characters).
pub fn validate_card_title(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_string();
    let len = trimmed.chars().count();
    if len == 0 {
        Err("Judul card wajib diisi".to_string())
    } else if len > 120 {
        Err("Judul card maksimal 120 karakter".to_string())
    } else {
        Ok(trimmed)
    }
}

/// Builds the `window.confirm` message shown before permanently deleting a list.
pub fn delete_list_confirm_message(list_name: &str) -> String {
    format!(
        "Hapus list \"{list_name}\" secara permanen? Semua card dan komentar di dalamnya akan ikut terhapus."
    )
}

/// Kanban list column with card list, inline rename, owner-only delete, and bottom card composer.
#[component]
pub fn BoardColumn(
    list_id: Uuid,
    #[prop(into)] list: Signal<Option<BoardList>>,
    #[prop(into)] my_role: Signal<String>,
    #[prop(into)] renaming_list_id: Signal<Option<Uuid>>,
    #[prop(into)] deleting_list_id: Signal<Option<Uuid>>,
    #[prop(into)] creating_card_list_id: Signal<Option<Uuid>>,
    #[prop(into)] rename_success: Signal<Option<(Uuid, u64)>>,
    #[prop(into)] card_created: Signal<Option<(Uuid, u64)>>,
    #[prop(into)] on_rename_list: Callback<(Uuid, String)>,
    #[prop(into)] on_delete_list: Callback<Uuid>,
    #[prop(into)] on_create_card: Callback<(Uuid, String, f64)>,
    #[prop(into)] on_open_card: Callback<Uuid>,
) -> impl IntoView {
    let renaming = RwSignal::new(false);
    let rename_value = RwSignal::new(String::new());
    let rename_error = RwSignal::new(None::<String>);
    let rename_input_ref = NodeRef::<html::Input>::new();

    let adding_card = RwSignal::new(false);
    let card_title = RwSignal::new(String::new());
    let card_title_error = RwSignal::new(None::<String>);
    let card_input_ref = NodeRef::<html::Input>::new();

    let prev_rename_nonce = RwSignal::new(rename_success.get_untracked().map(|(_, n)| n));
    let prev_card_nonce = RwSignal::new(card_created.get_untracked().map(|(_, n)| n));

    let can_edit = move || can_edit_board_content(&my_role.get());
    let can_delete = move || can_delete_list(&my_role.get());
    let rename_pending = move || renaming_list_id.get() == Some(list_id);
    let delete_pending = move || deleting_list_id.get() == Some(list_id);
    let add_card_pending = move || creating_card_list_id.get() == Some(list_id);
    let header_busy = move || rename_pending() || delete_pending();

    Effect::new(move |_| {
        if !can_edit() {
            renaming.set(false);
            rename_error.set(None);
            adding_card.set(false);
            card_title_error.set(None);
        }
    });

    Effect::new(move |_| {
        if renaming.get()
            && let Some(el) = rename_input_ref.get()
        {
            let _ = el.focus();
            el.select();
        }
    });

    Effect::new(move |_| {
        if adding_card.get()
            && let Some(el) = card_input_ref.get()
        {
            let _ = el.focus();
        }
    });

    Effect::new(move |_| {
        if let Some((updated_id, nonce)) = rename_success.get()
            && Some(nonce) != prev_rename_nonce.get_untracked()
        {
            prev_rename_nonce.set(Some(nonce));
            if updated_id == list_id {
                renaming.set(false);
                rename_error.set(None);
            }
        }
    });

    Effect::new(move |_| {
        if let Some((target_list_id, nonce)) = card_created.get()
            && Some(nonce) != prev_card_nonce.get_untracked()
        {
            prev_card_nonce.set(Some(nonce));
            if target_list_id == list_id {
                card_title.set(String::new());
                card_title_error.set(None);
                adding_card.set(false);
            }
        }
    });

    let start_rename = move || {
        if !can_edit_board_content(&my_role.get_untracked()) || header_busy() {
            return;
        }
        let current_name = list.get_untracked().map(|l| l.name).unwrap_or_default();
        rename_value.set(current_name);
        rename_error.set(None);
        renaming.set(true);
    };

    let cancel_rename = move || {
        if renaming_list_id.get_untracked() == Some(list_id) {
            return;
        }
        renaming.set(false);
        rename_error.set(None);
    };

    let on_submit_rename = move |ev: SubmitEvent| {
        ev.prevent_default();
        if renaming_list_id.get_untracked() == Some(list_id) {
            return;
        }

        match validate_list_name(&rename_value.get_untracked()) {
            Ok(trimmed) => {
                if list.get_untracked().is_some_and(|l| l.name == trimmed) {
                    rename_error.set(None);
                    renaming.set(false);
                    return;
                }
                rename_error.set(None);
                on_rename_list.run((list_id, trimmed));
            }
            Err(err) => {
                rename_error.set(Some(err));
            }
        }
    };

    let on_submit_card = move |ev: SubmitEvent| {
        ev.prevent_default();
        if creating_card_list_id.get_untracked() == Some(list_id) {
            return;
        }

        match validate_card_title(&card_title.get_untracked()) {
            Ok(trimmed) => {
                let last_pos = list
                    .get_untracked()
                    .and_then(|l| l.cards.last().map(|c| c.position));
                let pos = next_append_position(last_pos);
                card_title_error.set(None);
                on_create_card.run((list_id, trimmed, pos));
            }
            Err(err) => {
                card_title_error.set(Some(err));
            }
        }
    };

    view! {
        <section
            aria-label=move || list.get().map(|l| l.name).unwrap_or_default()
            class="w-72 shrink-0 bg-slate-200 rounded-lg p-3 flex flex-col space-y-2"
        >
            <Show
                when=move || renaming.get()
                fallback=move || {
                    view! {
                        <div class="flex items-start justify-between gap-2">
                            <Show
                                when=can_edit
                                fallback=move || {
                                    view! {
                                        <h3 class="text-sm font-semibold text-slate-700 wrap-break-word min-w-0">
                                            {move || list.get().map(|l| l.name).unwrap_or_default()}
                                        </h3>
                                    }
                                }
                            >
                                <button
                                    type="button"
                                    class="flex-1 min-w-0 text-left text-sm font-semibold text-slate-700 wrap-break-word rounded-md hover:text-slate-900 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50"
                                    title="Klik untuk ganti nama list"
                                    disabled=header_busy
                                    on:click=move |_| start_rename()
                                >
                                    {move || list.get().map(|l| l.name).unwrap_or_default()}
                                </button>
                                <div class="flex items-center gap-1 shrink-0">
                                    <Button
                                        variant=ButtonVariant::Icon
                                        class="text-slate-600 hover:bg-slate-100 hover:text-slate-900"
                                        disabled=header_busy
                                        aria_label="Ganti nama list"
                                        on_click=move |_| start_rename()
                                    >
                                        <svg
                                            xmlns="http://www.w3.org/2000/svg"
                                            fill="none"
                                            viewBox="0 0 24 24"
                                            stroke-width="1.5"
                                            stroke="currentColor"
                                            class="h-5 w-5"
                                            aria-hidden="true"
                                        >
                                            <path
                                                stroke-linecap="round"
                                                stroke-linejoin="round"
                                                d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L10.582 16.07a4.5 4.5 0 0 1-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 0 1 1.13-1.897l8.932-8.931Zm0 0L19.5 7.125"
                                            />
                                        </svg>
                                    </Button>

                                    <Show when=can_delete>
                                        <Button
                                            variant=ButtonVariant::Icon
                                            class="text-slate-600 hover:bg-danger-100 hover:text-danger-700"
                                            disabled=header_busy
                                            aria_label="Hapus list"
                                            on_click=move |_| {
                                                if header_busy() {
                                                    return;
                                                }
                                                let name = list
                                                    .get_untracked()
                                                    .map(|l| l.name)
                                                    .unwrap_or_default();
                                                let msg = delete_list_confirm_message(&name);
                                                if window().confirm_with_message(&msg).unwrap_or(false) {
                                                    on_delete_list.run(list_id);
                                                }
                                            }
                                        >
                                            <svg
                                                xmlns="http://www.w3.org/2000/svg"
                                                fill="none"
                                                viewBox="0 0 24 24"
                                                stroke-width="1.5"
                                                stroke="currentColor"
                                                class="h-5 w-5"
                                                aria-hidden="true"
                                            >
                                                <path
                                                    stroke-linecap="round"
                                                    stroke-linejoin="round"
                                                    d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0"
                                                />
                                            </svg>
                                        </Button>
                                    </Show>
                                </div>
                            </Show>
                        </div>
                    }
                }
            >
                {
                    view! {
                        <form class="space-y-2" novalidate on:submit=on_submit_rename>
                            <div>
                                <label for=format!("rename-list-{list_id}") class="sr-only">
                                    "Nama list"
                                </label>
                                <input
                                    id=format!("rename-list-{list_id}")
                                    node_ref=rename_input_ref
                                    name="name"
                                    type="text"
                                    placeholder="Nama list"
                                    class=move || input_class(rename_error.get().is_some())
                                    prop:value=move || rename_value.get()
                                    on:input=move |ev| {
                                        rename_value.set(event_target_value(&ev));
                                        rename_error.set(None);
                                    }
                                    on:keydown=move |ev: KeyboardEvent| {
                                        if ev.key() == "Escape" {
                                            cancel_rename();
                                        }
                                    }
                                />
                                <Show when=move || rename_error.get().is_some()>
                                    <p class="mt-1 text-xs text-danger-600">
                                        {move || rename_error.get().unwrap_or_default()}
                                    </p>
                                </Show>
                            </div>
                            <div class="flex items-center gap-2">
                                <Button button_type="submit" disabled=rename_pending>
                                    {move || {
                                        if rename_pending() {
                                            "Menyimpan…"
                                        } else {
                                            "Simpan"
                                        }
                                    }}
                                </Button>
                                <Button
                                    variant=ButtonVariant::Secondary
                                    disabled=rename_pending
                                    on_click=move |_| cancel_rename()
                                >
                                    "Batal"
                                </Button>
                            </div>
                        </form>
                    }
                    .into_any()
                }
            </Show>

            <Show when=move || list.get().is_some_and(|l| !l.cards.is_empty())>
                <div class="space-y-2 overflow-y-auto min-h-0">
                    <For
                        each=move || list.get().map(|l| l.cards).unwrap_or_default()
                        key=|c| {
                            (
                                c.id,
                                c.title.clone(),
                                c.assignee.as_ref().map(|u| (u.id, u.name.clone())),
                                c.comment_count,
                            )
                        }
                        children=move |card| view! { <CardItem card=card on_open=on_open_card /> }
                    />
                </div>
            </Show>

            <Show when=can_edit>
                <Show
                    when=move || adding_card.get()
                    fallback=move || {
                        view! {
                            <Button
                                variant=ButtonVariant::Secondary
                                class="w-full"
                                disabled=delete_pending
                                on_click=move |_| {
                                    card_title.set(String::new());
                                    card_title_error.set(None);
                                    adding_card.set(true);
                                }
                            >
                                "+ Tambah card"
                            </Button>
                        }
                    }
                >
                    {
                        view! {
                            <form class="space-y-2" novalidate on:submit=on_submit_card>
                                <div>
                                    <label for=format!("new-card-title-{list_id}") class="sr-only">
                                        "Judul card"
                                    </label>
                                    <input
                                        id=format!("new-card-title-{list_id}")
                                        node_ref=card_input_ref
                                        name="title"
                                        type="text"
                                        placeholder="Masukkan judul card…"
                                        class=move || input_class(card_title_error.get().is_some())
                                        prop:value=move || card_title.get()
                                        on:input=move |ev| {
                                            card_title.set(event_target_value(&ev));
                                            card_title_error.set(None);
                                        }
                                        on:keydown=move |ev: KeyboardEvent| {
                                            if ev.key() == "Escape" && !add_card_pending() {
                                                adding_card.set(false);
                                                card_title_error.set(None);
                                            }
                                        }
                                    />
                                    <Show when=move || card_title_error.get().is_some()>
                                        <p class="mt-1 text-xs text-danger-600">
                                            {move || card_title_error.get().unwrap_or_default()}
                                        </p>
                                    </Show>
                                </div>
                                <div class="flex items-center gap-2">
                                    <Button button_type="submit" disabled=add_card_pending>
                                        {move || {
                                            if add_card_pending() {
                                                "Menyimpan…"
                                            } else {
                                                "Tambah card"
                                            }
                                        }}
                                    </Button>
                                    <Button
                                        variant=ButtonVariant::Secondary
                                        disabled=add_card_pending
                                        on_click=move |_| {
                                            adding_card.set(false);
                                            card_title_error.set(None);
                                        }
                                    >
                                        "Batal"
                                    </Button>
                                </div>
                            </form>
                        }
                        .into_any()
                    }
                </Show>
            </Show>
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::{
        POSITION_STEP, can_delete_list, can_edit_board_content, delete_list_confirm_message,
        next_append_position, validate_card_title, validate_list_name,
    };

    #[test]
    fn calculates_append_position_for_empty_and_non_empty_collections() {
        assert_eq!(next_append_position(None), POSITION_STEP);
        assert_eq!(next_append_position(Some(0.0)), 1024.0);
        assert_eq!(next_append_position(Some(1024.0)), 2048.0);
        assert_eq!(next_append_position(Some(2560.5)), 3584.5);
        assert_eq!(next_append_position(Some(f64::NAN)), POSITION_STEP);
        assert_eq!(next_append_position(Some(f64::INFINITY)), POSITION_STEP);
    }

    #[test]
    fn role_helpers_hide_controls_for_viewer_and_restrict_delete_to_owner() {
        assert!(can_edit_board_content("owner"));
        assert!(can_edit_board_content("member"));
        assert!(!can_edit_board_content("viewer"));
        assert!(!can_edit_board_content("unknown"));

        assert!(can_delete_list("owner"));
        assert!(!can_delete_list("member"));
        assert!(!can_delete_list("viewer"));
        assert!(!can_delete_list("unknown"));
    }

    #[test]
    fn validates_list_name_and_card_title_boundaries() {
        assert_eq!(validate_list_name("  To Do  "), Ok("To Do".to_string()));
        assert_eq!(validate_list_name(&"é".repeat(50)), Ok("é".repeat(50)));
        assert_eq!(
            validate_list_name("   \n "),
            Err("Nama list wajib diisi".to_string())
        );
        assert_eq!(
            validate_list_name(&"a".repeat(51)),
            Err("Nama list maksimal 50 karakter".to_string())
        );

        assert_eq!(
            validate_card_title("  Buat UI board  "),
            Ok("Buat UI board".to_string())
        );
        assert_eq!(validate_card_title(&"é".repeat(120)), Ok("é".repeat(120)));
        assert_eq!(
            validate_card_title("  "),
            Err("Judul card wajib diisi".to_string())
        );
        assert_eq!(
            validate_card_title(&"c".repeat(121)),
            Err("Judul card maksimal 120 karakter".to_string())
        );
    }

    #[test]
    fn builds_clear_delete_list_confirm_message() {
        let msg = delete_list_confirm_message("Doing");
        assert!(msg.contains("Doing"));
        assert!(msg.contains("Hapus list"));
    }
}

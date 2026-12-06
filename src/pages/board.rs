use leptos::{
    ev::{Event, SubmitEvent},
    prelude::*,
    web_sys::HtmlTextAreaElement,
};
use leptos_meta::Title;
use leptos_router::{
    NavigateOptions,
    components::A,
    hooks::{use_navigate, use_params_map},
};
use uuid::Uuid;
use wasm_bindgen::JsCast;

use crate::{
    api::{
        boards::{delete_board, get_board, update_board},
        members::{add_member, leave_board, remove_member, set_member_role},
    },
    components::{
        Button, ButtonVariant, MembersModal, Modal, Navbar, RoleBadge, ToastState,
        members_modal::is_board_owner, parse_server_error, role_badge::role_badge_spec,
    },
    models::BoardDetail,
    pages::{boards::validate_board_form, input_class},
    state::AuthState,
};

/// Parses the `:id` route parameter as a board UUID.
pub fn parse_board_id(raw: &str) -> Option<Uuid> {
    Uuid::parse_str(raw.trim()).ok()
}

/// Builds the `window.confirm` message shown before permanently deleting a board.
pub fn delete_board_confirm_message(board_name: &str) -> String {
    format!(
        "Hapus board \"{board_name}\" secara permanen? Semua list, card, dan komentar di dalamnya akan ikut terhapus."
    )
}

fn is_unauthenticated_error(err: &ServerFnError) -> bool {
    matches!(err, ServerFnError::ServerError(msg) if msg.starts_with("UNAUTHENTICATED:"))
}

fn textarea_target_value(ev: &Event) -> Option<String> {
    ev.target()
        .and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok())
        .map(|el| el.value())
}

/// Authenticated `/boards/:id` page with board header, owner board management, and MembersModal.
#[component]
pub fn BoardPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let toast = expect_context::<ToastState>();
    let params = use_params_map();
    let navigate = use_navigate();

    let board_id_memo =
        Memo::new(move |_| params.read().get("id").and_then(|raw| parse_board_id(&raw)));

    let board_res = Resource::new(
        move || board_id_memo.get(),
        |maybe_id| async move {
            match maybe_id {
                Some(id) => get_board(id).await.map(Some),
                None => Ok(None),
            }
        },
    );

    let current_detail = RwSignal::new(None::<BoardDetail>);

    let members_modal_open = RwSignal::new(false);
    let edit_modal_open = RwSignal::new(false);

    let edit_name = RwSignal::new(String::new());
    let edit_description = RwSignal::new(String::new());
    let edit_name_error = RwSignal::new(None::<String>);
    let edit_description_error = RwSignal::new(None::<String>);

    let changing_role_user_id = RwSignal::new(None::<Uuid>);
    let removing_user_id = RwSignal::new(None::<Uuid>);
    let add_success_count = RwSignal::new(0u64);
    let role_sync_nonce = RwSignal::new(0u64);

    Effect::new(move |_| {
        let _ = board_id_memo.get();
        members_modal_open.set(false);
        edit_modal_open.set(false);
        changing_role_user_id.set(None);
        removing_user_id.set(None);
    });

    Effect::new(move |_| match board_res.get() {
        Some(Ok(Some(detail))) => current_detail.set(Some(detail)),
        Some(Ok(None)) => current_detail.set(None),
        Some(Err(err)) => {
            if is_unauthenticated_error(&err) {
                auth.set_user(None);
            }
            current_detail.set(None);
        }
        None => {}
    });

    let update_board_action = Action::new(
        |(board_id, name, description): &(Uuid, String, Option<String>)| {
            let board_id = *board_id;
            let name = name.clone();
            let description = description.clone();
            async move { update_board(board_id, name, description).await }
        },
    );

    let delete_board_action = Action::new(|board_id: &Uuid| {
        let board_id = *board_id;
        async move { delete_board(board_id).await }
    });

    let add_member_action = Action::new(|(board_id, email, role): &(Uuid, String, String)| {
        let board_id = *board_id;
        let email = email.clone();
        let role = role.clone();
        async move { add_member(board_id, email, role).await }
    });

    let set_role_action = Action::new(|(board_id, user_id, role): &(Uuid, Uuid, String)| {
        let board_id = *board_id;
        let user_id = *user_id;
        let role = role.clone();
        async move { set_member_role(board_id, user_id, role).await }
    });

    let remove_member_action = Action::new(|(board_id, user_id): &(Uuid, Uuid)| {
        let board_id = *board_id;
        let user_id = *user_id;
        async move { remove_member(board_id, user_id).await }
    });

    let leave_board_action = Action::new(|board_id: &Uuid| {
        let board_id = *board_id;
        async move { leave_board(board_id).await }
    });

    Effect::new(move |_| {
        if let Some(result) = update_board_action.value().get() {
            update_board_action.clear();
            match result {
                Ok(_) => {
                    edit_modal_open.set(false);
                    toast.show_success("Board berhasil diperbarui");
                    board_res.refetch();
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    let nav_on_delete = navigate.clone();
    Effect::new(move |_| {
        if let Some(result) = delete_board_action.value().get() {
            delete_board_action.clear();
            match result {
                Ok(()) => {
                    toast.show_success("Board berhasil dihapus");
                    nav_on_delete(
                        "/boards",
                        NavigateOptions {
                            replace: true,
                            ..Default::default()
                        },
                    );
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    Effect::new(move |_| {
        if let Some(result) = add_member_action.value().get() {
            add_member_action.clear();
            match result {
                Ok(member) => {
                    add_success_count.update(|n| *n += 1);
                    toast.show_success(format!("{} ditambahkan ke board", member.name));
                    board_res.refetch();
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    Effect::new(move |_| {
        if let Some(result) = set_role_action.value().get() {
            set_role_action.clear();
            changing_role_user_id.set(None);
            match result {
                Ok(member) => {
                    let (label, _) = role_badge_spec(&member.role);
                    toast
                        .show_success(format!("Role {} diperbarui menjadi {}", member.name, label));
                    board_res.refetch();
                }
                Err(err) => {
                    role_sync_nonce.update(|n| *n += 1);
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    Effect::new(move |_| {
        if let Some(result) = remove_member_action.value().get() {
            remove_member_action.clear();
            removing_user_id.set(None);
            match result {
                Ok(()) => {
                    toast.show_success("Anggota berhasil dikeluarkan");
                    board_res.refetch();
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    let nav_on_leave = navigate;
    Effect::new(move |_| {
        if let Some(result) = leave_board_action.value().get() {
            leave_board_action.clear();
            match result {
                Ok(()) => {
                    members_modal_open.set(false);
                    toast.show_success("Anda telah keluar dari board");
                    nav_on_leave(
                        "/boards",
                        NavigateOptions {
                            replace: true,
                            ..Default::default()
                        },
                    );
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    let close_members_modal = Callback::new(move |()| {
        let busy = add_member_action.pending().get_untracked()
            || leave_board_action.pending().get_untracked()
            || changing_role_user_id.get_untracked().is_some()
            || removing_user_id.get_untracked().is_some();
        if busy {
            return;
        }
        members_modal_open.set(false);
    });

    let close_edit_modal = Callback::new(move |()| {
        if update_board_action.pending().get_untracked() {
            return;
        }
        edit_modal_open.set(false);
    });

    let on_submit_edit = move |ev: SubmitEvent| {
        ev.prevent_default();
        if update_board_action.pending().get_untracked() {
            return;
        }

        let Some(bid) = board_id_memo.get_untracked() else {
            return;
        };

        let raw_name = edit_name.get_untracked();
        let raw_desc = edit_description.get_untracked();

        match validate_board_form(&raw_name, &raw_desc) {
            Ok(values) => {
                edit_name_error.set(None);
                edit_description_error.set(None);
                update_board_action.clear();
                update_board_action.dispatch((bid, values.name, values.description));
            }
            Err(errors) => {
                edit_name_error.set(errors.name);
                edit_description_error.set(errors.description);
            }
        }
    };

    let on_add_member = Callback::new(move |(email, role): (String, String)| {
        if let Some(bid) = board_id_memo.get_untracked() {
            add_member_action.clear();
            add_member_action.dispatch((bid, email, role));
        }
    });

    let on_change_member_role = Callback::new(move |(user_id, role): (Uuid, String)| {
        if let Some(bid) = board_id_memo.get_untracked() {
            changing_role_user_id.set(Some(user_id));
            set_role_action.clear();
            set_role_action.dispatch((bid, user_id, role));
        }
    });

    let on_remove_member = Callback::new(move |user_id: Uuid| {
        if let Some(bid) = board_id_memo.get_untracked() {
            removing_user_id.set(Some(user_id));
            remove_member_action.clear();
            remove_member_action.dispatch((bid, user_id));
        }
    });

    let on_leave_board = Callback::new(move |()| {
        if let Some(bid) = board_id_memo.get_untracked() {
            leave_board_action.clear();
            leave_board_action.dispatch(bid);
        }
    });

    let my_role_signal =
        Signal::derive(move || current_detail.get().map(|d| d.my_role).unwrap_or_default());
    let members_signal =
        Signal::derive(move || current_detail.get().map(|d| d.members).unwrap_or_default());

    view! {
        <Title text=move || match current_detail.get() {
            Some(d) => format!("{} — TaskFlow", d.board.name),
            None => "Board — TaskFlow".to_string(),
        } />
        <Navbar />
        <div class="px-4 py-6 md:px-6 md:py-8 space-y-4">
            <div>
                <A
                    href="/boards"
                    attr:class="inline-flex items-center gap-1 text-sm font-medium text-primary-600 hover:text-primary-700 rounded-md focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden"
                >
                    "← Kembali ke daftar board"
                </A>
            </div>

            <Transition fallback=BoardLoading>
                {move || {
                    board_res.get().map(|result| match result {
                        Ok(Some(detail)) => {
                            let board = detail.board;
                            let board_id = board.id;
                            let board_name = board.name;
                            let board_description = board.description;
                            let my_role = detail.my_role;
                            let is_owner = is_board_owner(&my_role);

                            let name_for_edit = board_name.clone();
                            let desc_for_edit = board_description.clone().unwrap_or_default();
                            let name_for_delete = board_name.clone();

                            view! {
                                <div class="space-y-4">
                                    <div class="flex flex-wrap items-start justify-between gap-4">
                                        <div class="space-y-1 min-w-0">
                                            <div class="flex flex-wrap items-center gap-2">
                                                <h1 class="text-2xl font-semibold text-slate-900 wrap-break-word">
                                                    {board_name}
                                                </h1>
                                                <RoleBadge role=my_role />
                                            </div>
                                            {board_description.map(|desc| {
                                                view! {
                                                    <p class="text-sm text-slate-600 wrap-break-word">
                                                        {desc}
                                                    </p>
                                                }
                                            })}
                                        </div>

                                        <div class="flex flex-wrap items-center gap-2 shrink-0">
                                            <Button
                                                variant=ButtonVariant::Secondary
                                                on_click=move |_| members_modal_open.set(true)
                                            >
                                                "Anggota"
                                            </Button>

                                            {is_owner.then(|| {
                                                view! {
                                                    <Button
                                                        variant=ButtonVariant::Secondary
                                                        disabled=move || delete_board_action.pending().get()
                                                        on_click=move |_| {
                                                            edit_name.set(name_for_edit.clone());
                                                            edit_description.set(desc_for_edit.clone());
                                                            edit_name_error.set(None);
                                                            edit_description_error.set(None);
                                                            edit_modal_open.set(true);
                                                        }
                                                    >
                                                        "Edit Board"
                                                    </Button>

                                                    <Button
                                                        variant=ButtonVariant::Danger
                                                        disabled=move || delete_board_action.pending().get()
                                                        on_click=move |_| {
                                                            if delete_board_action.pending().get_untracked() {
                                                                return;
                                                            }
                                                            let msg = delete_board_confirm_message(&name_for_delete);
                                                            if window().confirm_with_message(&msg).unwrap_or(false) {
                                                                delete_board_action.clear();
                                                                delete_board_action.dispatch(board_id);
                                                            }
                                                        }
                                                    >
                                                        {move || {
                                                            if delete_board_action.pending().get() {
                                                                "Menghapus…"
                                                            } else {
                                                                "Hapus Board"
                                                            }
                                                        }}
                                                    </Button>
                                                }
                                            })}
                                        </div>
                                    </div>

                                    <div class="flex gap-4 overflow-x-auto items-start pb-4">
                                        <div class="w-full rounded-lg border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
                                            "Daftar list dan card akan tersedia pada langkah berikutnya."
                                        </div>
                                    </div>
                                </div>
                            }.into_any()
                        }
                        Ok(None) => view! {
                            <div class="max-w-5xl rounded-lg bg-white p-6 shadow-xs border border-slate-200 space-y-4">
                                <p
                                    role="alert"
                                    class="rounded-md bg-danger-100 px-3 py-2 text-sm text-danger-700"
                                >
                                    "Board tidak ditemukan."
                                </p>
                                <A href="/boards" attr:class=ButtonVariant::Primary.classes()>
                                    "Kembali ke daftar board"
                                </A>
                            </div>
                        }.into_any(),
                        Err(err) => {
                            let msg = parse_server_error(&err);
                            view! {
                                <div class="max-w-5xl rounded-lg bg-white p-6 shadow-xs border border-slate-200 space-y-4">
                                    <p
                                        role="alert"
                                        class="rounded-md bg-danger-100 px-3 py-2 text-sm text-danger-700"
                                    >
                                        {msg}
                                    </p>
                                    <div class="flex flex-wrap items-center gap-2">
                                        <A href="/boards" attr:class=ButtonVariant::Primary.classes()>
                                            "Kembali ke daftar board"
                                        </A>
                                        <Button
                                            variant=ButtonVariant::Secondary
                                            on_click=move |_| board_res.refetch()
                                        >
                                            "Muat ulang"
                                        </Button>
                                    </div>
                                </div>
                            }.into_any()
                        }
                    })
                }}
            </Transition>
        </div>

        <MembersModal
            open=members_modal_open
            on_close=close_members_modal
            my_role=my_role_signal
            members=members_signal
            add_pending=add_member_action.pending()
            leave_pending=leave_board_action.pending()
            changing_role_user_id=changing_role_user_id
            removing_user_id=removing_user_id
            add_success_count=add_success_count
            role_sync_nonce=role_sync_nonce
            on_add=on_add_member
            on_change_role=on_change_member_role
            on_remove=on_remove_member
            on_leave=on_leave_board
        />

        <Modal open=edit_modal_open title="Edit Board" on_close=close_edit_modal max_width="max-w-lg">
            <form class="space-y-4" novalidate on:submit=on_submit_edit>
                <div>
                    <label
                        for="edit-board-name"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Nama board"
                    </label>
                    <input
                        id="edit-board-name"
                        name="name"
                        type="text"
                        placeholder="Mis. Proyek TaskFlow"
                        class=move || input_class(edit_name_error.get().is_some())
                        prop:value=move || edit_name.get()
                        on:input=move |ev| {
                            edit_name.set(event_target_value(&ev));
                            edit_name_error.set(None);
                        }
                    />
                    <Show when=move || edit_name_error.get().is_some()>
                        <p class="mt-1 text-xs text-danger-600">
                            {move || edit_name_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                </div>

                <div>
                    <label
                        for="edit-board-description"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Deskripsi (opsional)"
                    </label>
                    <textarea
                        id="edit-board-description"
                        name="description"
                        rows="3"
                        placeholder="Catatan singkat tentang board ini"
                        class=move || input_class(edit_description_error.get().is_some())
                        prop:value=move || edit_description.get()
                        on:input=move |ev| {
                            if let Some(val) = textarea_target_value(&ev) {
                                edit_description.set(val);
                                edit_description_error.set(None);
                            }
                        }
                    />
                    <Show when=move || edit_description_error.get().is_some()>
                        <p class="mt-1 text-xs text-danger-600">
                            {move || edit_description_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                </div>

                <div class="flex items-center justify-end gap-2">
                    <Button
                        variant=ButtonVariant::Secondary
                        disabled=move || update_board_action.pending().get()
                        on_click=move |_| close_edit_modal.run(())
                    >
                        "Batal"
                    </Button>
                    <Button
                        button_type="submit"
                        disabled=move || update_board_action.pending().get()
                    >
                        {move || {
                            if update_board_action.pending().get() {
                                "Menyimpan…"
                            } else {
                                "Simpan"
                            }
                        }}
                    </Button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn BoardLoading() -> impl IntoView {
    view! {
        <div class="space-y-4" aria-busy="true">
            <p class="text-sm text-slate-500">"Memuat…"</p>
            <div class="animate-pulse rounded-lg bg-slate-200 h-20"></div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{delete_board_confirm_message, parse_board_id};

    #[test]
    fn parses_valid_uuid_params_and_rejects_invalid_ones() {
        let id = Uuid::nil();
        assert_eq!(parse_board_id(&id.to_string()), Some(id));
        assert_eq!(parse_board_id(&format!("  {id}  ")), Some(id));
        assert_eq!(parse_board_id("not-a-uuid"), None);
        assert_eq!(parse_board_id(""), None);
    }

    #[test]
    fn builds_clear_delete_board_confirm_message() {
        let msg = delete_board_confirm_message("Proyek Q1");
        assert!(msg.contains("Proyek Q1"));
        assert!(msg.contains("Hapus board"));
    }
}

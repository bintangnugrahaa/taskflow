use leptos::{
    ev::{Event, SubmitEvent},
    prelude::*,
    web_sys::HtmlSelectElement,
};
use uuid::Uuid;
use wasm_bindgen::JsCast;

use crate::{
    components::{Button, ButtonVariant, Modal, RoleBadge, input_class, validate_email_field},
    models::MemberDto,
};

const ROW_SELECT_CLASS: &str = "rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 focus:border-primary-500 focus:ring-2 focus:ring-primary-500 focus:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed";

/// Returns `true` when the active user's role on the board is `"owner"`.
pub fn is_board_owner(my_role: &str) -> bool {
    my_role == "owner"
}

/// Returns `true` when the active user can leave the board (`"member"` or `"viewer"`).
pub fn can_leave_board(my_role: &str) -> bool {
    matches!(my_role, "member" | "viewer")
}

/// Returns `true` when the active user can change role or remove the given member row.
pub fn can_manage_member_row(my_role: &str, member_role: &str) -> bool {
    is_board_owner(my_role) && member_role != "owner"
}

/// Returns `true` when `role` is a valid assignable non-owner board role.
pub fn is_grantable_role(role: &str) -> bool {
    matches!(role, "member" | "viewer")
}

/// Builds the `window.confirm` message shown before removing a board member.
pub fn remove_member_confirm_message(member_name: &str) -> String {
    format!(
        "Keluarkan {member_name} dari board ini? Penugasan card miliknya di board ini akan dilepas."
    )
}

/// Returns the `window.confirm` message shown before leaving a board.
pub fn leave_board_confirm_message() -> &'static str {
    "Keluar dari board ini? Anda tidak lagi memiliki akses ke board ini kecuali ditambahkan kembali oleh Owner."
}

fn select_target_value(ev: &Event) -> Option<String> {
    ev.target()
        .and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
        .map(|el| el.value())
}

/// Modal dialog for viewing and managing board members according to the user's role.
#[component]
pub fn MembersModal(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] my_role: Signal<String>,
    #[prop(into)] members: Signal<Vec<MemberDto>>,
    #[prop(into)] add_pending: Signal<bool>,
    #[prop(into)] leave_pending: Signal<bool>,
    #[prop(into)] changing_role_user_id: Signal<Option<Uuid>>,
    #[prop(into)] removing_user_id: Signal<Option<Uuid>>,
    #[prop(into)] add_success_count: Signal<u64>,
    #[prop(into)] role_sync_nonce: Signal<u64>,
    #[prop(into)] on_add: Callback<(String, String)>,
    #[prop(into)] on_change_role: Callback<(Uuid, String)>,
    #[prop(into)] on_remove: Callback<Uuid>,
    #[prop(into)] on_leave: Callback<()>,
) -> impl IntoView {
    let is_owner = move || is_board_owner(&my_role.get());
    let can_leave = move || can_leave_board(&my_role.get());
    let row_busy =
        move || changing_role_user_id.get().is_some() || removing_user_id.get().is_some();

    view! {
        <Modal open=open title="Anggota Board" on_close=on_close max_width="max-w-lg">
            <div class="space-y-4">
                <Show when=is_owner>
                    <AddMemberForm
                        open=open
                        add_pending=add_pending
                        add_success_count=add_success_count
                        on_add=on_add
                    />
                </Show>

                <div class="space-y-2">
                    <h3 class="text-sm font-semibold text-slate-700">
                        {move || format!("Daftar Anggota ({})", members.get().len())}
                    </h3>

                    <div class="space-y-2 max-h-96 overflow-y-auto">
                        <For
                            each=move || members.get()
                            key=|m| {
                                (
                                    m.user_id,
                                    m.name.clone(),
                                    m.email.clone(),
                                    m.role.clone(),
                                )
                            }
                            children=move |member| {
                                view! {
                                    <MemberRow
                                        member=member
                                        my_role=my_role
                                        row_busy=row_busy
                                        removing_user_id=removing_user_id
                                        role_sync_nonce=role_sync_nonce
                                        on_change_role=on_change_role
                                        on_remove=on_remove
                                    />
                                }
                            }
                        />
                    </div>
                </div>

                <Show when=can_leave>
                    <div class="flex justify-end">
                        <Button
                            variant=ButtonVariant::Danger
                            disabled=leave_pending
                            on_click=move |_| {
                                if window()
                                    .confirm_with_message(leave_board_confirm_message())
                                    .unwrap_or(false)
                                {
                                    on_leave.run(());
                                }
                            }
                        >
                            {move || {
                                if leave_pending.get() {
                                    "Keluar…"
                                } else {
                                    "Keluar dari board"
                                }
                            }}
                        </Button>
                    </div>
                </Show>
            </div>
        </Modal>
    }
}

#[component]
fn AddMemberForm(
    open: Signal<bool>,
    add_pending: Signal<bool>,
    add_success_count: Signal<u64>,
    on_add: Callback<(String, String)>,
) -> impl IntoView {
    let email = RwSignal::new(String::new());
    let role = RwSignal::new("member".to_string());
    let email_error = RwSignal::new(None::<String>);
    let prev_add_count = RwSignal::new(add_success_count.get_untracked());

    Effect::new(move |_| {
        if !open.get() {
            email.set(String::new());
            role.set("member".to_string());
            email_error.set(None);
        }
    });

    Effect::new(move |_| {
        let current = add_success_count.get();
        if current != prev_add_count.get_untracked() {
            prev_add_count.set(current);
            email.set(String::new());
            role.set("member".to_string());
            email_error.set(None);
        }
    });

    let on_submit_add = move |ev: SubmitEvent| {
        ev.prevent_default();
        if add_pending.get_untracked() {
            return;
        }

        let trimmed_email = email.get_untracked().trim().to_string();
        if let Some(err) = validate_email_field(&trimmed_email) {
            email_error.set(Some(err));
            return;
        }

        let selected_role = role.get_untracked();
        let target_role = if is_grantable_role(&selected_role) {
            selected_role
        } else {
            "member".to_string()
        };

        email_error.set(None);
        on_add.run((trimmed_email, target_role));
    };

    view! {
        <form class="space-y-4" novalidate on:submit=on_submit_add>
            <div class="grid gap-2 sm:grid-cols-3 sm:items-start">
                <div class="sm:col-span-2">
                    <label
                        for="member-email"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Email anggota"
                    </label>
                    <input
                        id="member-email"
                        name="email"
                        type="email"
                        placeholder="nama@contoh.com"
                        class=move || input_class(email_error.get().is_some())
                        prop:value=move || email.get()
                        on:input=move |ev| {
                            email.set(event_target_value(&ev));
                            email_error.set(None);
                        }
                    />
                    <Show when=move || email_error.get().is_some()>
                        <p class="mt-1 text-xs text-danger-600">
                            {move || email_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                </div>
                <div>
                    <label
                        for="member-role"
                        class="block text-sm font-medium text-slate-700 mb-1"
                    >
                        "Role"
                    </label>
                    <select
                        id="member-role"
                        name="role"
                        class=input_class(false)
                        prop:value=move || role.get()
                        on:change=move |ev| {
                            if let Some(val) = select_target_value(&ev)
                                && is_grantable_role(&val)
                            {
                                role.set(val);
                            }
                        }
                    >
                        <option value="member" selected=move || role.get() == "member">
                            "Member"
                        </option>
                        <option value="viewer" selected=move || role.get() == "viewer">
                            "Viewer"
                        </option>
                    </select>
                </div>
            </div>

            <div class="flex justify-end">
                <Button button_type="submit" disabled=add_pending>
                    {move || {
                        if add_pending.get() {
                            "Menyimpan…"
                        } else {
                            "Tambah"
                        }
                    }}
                </Button>
            </div>
        </form>
    }
    .into_any()
}

#[component]
fn MemberRow(
    member: MemberDto,
    my_role: Signal<String>,
    #[prop(into)] row_busy: Signal<bool>,
    removing_user_id: Signal<Option<Uuid>>,
    role_sync_nonce: Signal<u64>,
    on_change_role: Callback<(Uuid, String)>,
    on_remove: Callback<Uuid>,
) -> impl IntoView {
    let member_id = member.user_id;
    let member_name = member.name.clone();
    let member_email = member.email.clone();
    let member_role = member.role.clone();
    let can_manage = move || can_manage_member_row(&my_role.get(), &member_role);

    let role_str: &'static str = if member.role == "viewer" {
        "viewer"
    } else {
        "member"
    };
    let is_member_opt = role_str == "member";
    let is_viewer_opt = role_str == "viewer";
    let member_name_sv = StoredValue::new(member.name);

    view! {
        <div class="rounded-lg border border-slate-200 bg-white p-3 flex flex-wrap items-center justify-between gap-2">
            <div class="min-w-0">
                <p class="text-sm font-medium text-slate-900 wrap-break-word">
                    {member_name}
                </p>
                <p class="text-xs text-slate-500 wrap-break-word">
                    {member_email}
                </p>
            </div>

            <div class="flex flex-wrap items-center gap-2 shrink-0">
                <RoleBadge role=member.role />

                <Show when=can_manage>
                    <select
                        aria-label=member_name_sv.with_value(|name| format!("Ubah role {name}"))
                        class=ROW_SELECT_CLASS
                        disabled=row_busy
                        prop:value=move || {
                            let _ = role_sync_nonce.get();
                            role_str
                        }
                        on:change=move |ev| {
                            if let Some(new_role) = select_target_value(&ev)
                                && is_grantable_role(&new_role)
                                && new_role != role_str
                            {
                                on_change_role.run((member_id, new_role));
                            }
                        }
                    >
                        <option value="member" selected=is_member_opt>
                            "Member"
                        </option>
                        <option value="viewer" selected=is_viewer_opt>
                            "Viewer"
                        </option>
                    </select>

                    <Button
                        variant=ButtonVariant::Danger
                        disabled=row_busy
                        on_click=move |_| {
                            let msg = member_name_sv
                                .with_value(|name| remove_member_confirm_message(name));
                            if window().confirm_with_message(&msg).unwrap_or(false) {
                                on_remove.run(member_id);
                            }
                        }
                    >
                        {move || {
                            if removing_user_id.get() == Some(member_id) {
                                "Mengeluarkan…"
                            } else {
                                "Keluarkan"
                            }
                        }}
                    </Button>
                </Show>
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::{
        can_leave_board, can_manage_member_row, is_board_owner, is_grantable_role,
        leave_board_confirm_message, remove_member_confirm_message,
    };
    use crate::components::{input_class, validate_email_field};

    #[test]
    fn role_visibility_helpers_hide_disallowed_controls() {
        assert!(is_board_owner("owner"));
        assert!(!is_board_owner("member"));
        assert!(!is_board_owner("viewer"));

        assert!(!can_leave_board("owner"));
        assert!(can_leave_board("member"));
        assert!(can_leave_board("viewer"));
        assert!(!can_leave_board("unknown"));

        assert!(!can_manage_member_row("owner", "owner"));
        assert!(can_manage_member_row("owner", "member"));
        assert!(can_manage_member_row("owner", "viewer"));

        assert!(!can_manage_member_row("member", "owner"));
        assert!(!can_manage_member_row("member", "member"));
        assert!(!can_manage_member_row("member", "viewer"));

        assert!(!can_manage_member_row("viewer", "owner"));
        assert!(!can_manage_member_row("viewer", "member"));
        assert!(!can_manage_member_row("viewer", "viewer"));
    }

    #[test]
    fn grantable_role_and_email_validation_match_rules() {
        assert!(is_grantable_role("member"));
        assert!(is_grantable_role("viewer"));
        assert!(!is_grantable_role("owner"));
        assert!(!is_grantable_role("admin"));

        assert_eq!(
            validate_email_field("  "),
            Some("Email wajib diisi".to_string())
        );
        assert_eq!(
            validate_email_field("bukan-email"),
            Some("Format email tidak valid".to_string())
        );
        assert_eq!(validate_email_field("budi@contoh.com"), None);

        assert!(input_class(true).contains("border-danger-600"));
        assert!(input_class(false).contains("border-slate-300"));
    }

    #[test]
    fn confirm_messages_are_clear_and_in_indonesian() {
        let remove_msg = remove_member_confirm_message("Budi");
        assert!(remove_msg.contains("Budi"));
        assert!(remove_msg.contains("Keluarkan"));

        let leave_msg = leave_board_confirm_message();
        assert!(leave_msg.contains("Keluar dari board"));
    }
}

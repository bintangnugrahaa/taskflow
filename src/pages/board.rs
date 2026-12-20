use leptos::{
    ev::{KeyboardEvent, SubmitEvent},
    html,
    prelude::*,
};
use leptos_meta::Title;
use leptos_router::{
    NavigateOptions,
    components::A,
    hooks::{use_navigate, use_params_map},
};
use uuid::Uuid;

use crate::{
    api::{
        boards::{delete_board, get_board, update_board},
        cards::{assign_card, create_card, delete_card, get_card, move_card, update_card},
        lists::{create_list, delete_list, move_list, rename_list},
        members::{add_member, leave_board, remove_member, set_member_role},
    },
    components::{
        BoardColumn, Button, ButtonVariant, CardModal, MembersModal, Modal, Navbar, RoleBadge,
        ToastState,
        board_column::{
            CardDropTarget, DragState, ListDropTarget, can_edit_board_content,
            compute_card_drop_position, compute_list_drop_position, next_append_position,
            validate_list_name,
        },
        members_modal::is_board_owner,
        parse_server_error,
        role_badge::role_badge_spec,
        textarea_target_value,
    },
    models::{BoardDetail, BoardList, CardDetail, CardSummary, ListDto},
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

fn apply_created_list(detail: &mut BoardDetail, list: ListDto) {
    if detail.board.id != list.board_id {
        return;
    }
    if !detail.lists.iter().any(|existing| existing.id == list.id) {
        detail.lists.push(BoardList {
            id: list.id,
            name: list.name,
            position: list.position,
            cards: Vec::new(),
        });
        detail
            .lists
            .sort_by(|a, b| a.position.total_cmp(&b.position));
    }
}

fn apply_renamed_list(detail: &mut BoardDetail, list: ListDto) {
    if let Some(target) = detail
        .lists
        .iter_mut()
        .find(|existing| existing.id == list.id)
    {
        target.name = list.name;
        target.position = list.position;
    }
}

fn apply_deleted_list(detail: &mut BoardDetail, list_id: Uuid) {
    detail.lists.retain(|existing| existing.id != list_id);
}

fn apply_created_card(detail: &mut BoardDetail, card: CardSummary) {
    if let Some(target_list) = detail.lists.iter_mut().find(|l| l.id == card.list_id)
        && !target_list
            .cards
            .iter()
            .any(|existing| existing.id == card.id)
    {
        target_list.cards.push(card);
        target_list
            .cards
            .sort_by(|a, b| a.position.total_cmp(&b.position));
    }
}

fn apply_updated_card(detail: &mut BoardDetail, updated: &CardDetail) {
    for list in &mut detail.lists {
        if let Some(card) = list.cards.iter_mut().find(|c| c.id == updated.id) {
            card.title = updated.title.clone();
            card.assignee = updated.assignee.clone();
            card.position = updated.position;
            return;
        }
    }
}

fn apply_assigned_card(detail: &mut BoardDetail, updated: &CardSummary) {
    for list in &mut detail.lists {
        if let Some(card) = list.cards.iter_mut().find(|c| c.id == updated.id) {
            *card = updated.clone();
            return;
        }
    }
}

fn apply_deleted_card(detail: &mut BoardDetail, card_id: Uuid) {
    for list in &mut detail.lists {
        list.cards.retain(|c| c.id != card_id);
    }
}

fn apply_moved_list(detail: &mut BoardDetail, list_id: Uuid, position: f64) {
    if let Some(target) = detail
        .lists
        .iter_mut()
        .find(|existing| existing.id == list_id)
    {
        target.position = position;
        detail
            .lists
            .sort_by(|a, b| a.position.total_cmp(&b.position));
    }
}

fn apply_moved_card(detail: &mut BoardDetail, card_id: Uuid, target_list_id: Uuid, position: f64) {
    if !detail.lists.iter().any(|l| l.id == target_list_id) {
        return;
    }
    let mut moved = None;
    for list in &mut detail.lists {
        if let Some(idx) = list.cards.iter().position(|c| c.id == card_id) {
            let mut card = list.cards.remove(idx);
            card.list_id = target_list_id;
            card.position = position;
            moved = Some(card);
            break;
        }
    }
    if let Some(card) = moved
        && let Some(target_list) = detail.lists.iter_mut().find(|l| l.id == target_list_id)
    {
        target_list.cards.push(card);
        target_list
            .cards
            .sort_by(|a, b| a.position.total_cmp(&b.position));
    }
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

    let adding_list = RwSignal::new(false);
    let new_list_name = RwSignal::new(String::new());
    let new_list_error = RwSignal::new(None::<String>);
    let new_list_input_ref = NodeRef::<html::Input>::new();

    let renaming_list_id = RwSignal::new(None::<Uuid>);
    let deleting_list_id = RwSignal::new(None::<Uuid>);
    let creating_card_list_id = RwSignal::new(None::<Uuid>);
    let action_nonce = RwSignal::new(0u64);
    let rename_success = RwSignal::new(None::<(Uuid, u64)>);
    let card_created = RwSignal::new(None::<(Uuid, u64)>);

    let selected_card_id = RwSignal::new(None::<Uuid>);
    let card_open_nonce = RwSignal::new(0u64);
    let card_save_nonce = RwSignal::new(0u64);
    let assignee_sync_nonce = RwSignal::new(0u64);

    let drag_state = RwSignal::new(None::<DragState>);
    let card_drop_target = RwSignal::new(None::<CardDropTarget>);
    let list_drop_target = RwSignal::new(None::<ListDropTarget>);

    let card_res = Resource::new(
        move || (selected_card_id.get(), card_open_nonce.get()),
        |(maybe_id, nonce)| async move {
            match maybe_id {
                Some(id) => Some(((id, nonce), get_card(id).await)),
                None => None,
            }
        },
    );

    Effect::new(move |_| {
        let _ = board_id_memo.get();
        members_modal_open.set(false);
        edit_modal_open.set(false);
        changing_role_user_id.set(None);
        removing_user_id.set(None);
        adding_list.set(false);
        new_list_name.set(String::new());
        new_list_error.set(None);
        renaming_list_id.set(None);
        deleting_list_id.set(None);
        creating_card_list_id.set(None);
        rename_success.set(None);
        card_created.set(None);
        selected_card_id.set(None);
        drag_state.set(None);
        card_drop_target.set(None);
        list_drop_target.set(None);
    });

    Effect::new(move |_| {
        if let Some(Some(((fetched_id, fetched_nonce), Err(ref err)))) = card_res.get()
            && selected_card_id.get_untracked() == Some(fetched_id)
            && card_open_nonce.get_untracked() == fetched_nonce
            && is_unauthenticated_error(err)
        {
            auth.set_user(None);
        }
    });

    Effect::new(move |_| {
        if adding_list.get()
            && let Some(el) = new_list_input_ref.get()
        {
            let _ = el.focus();
        }
    });

    Effect::new(move |_| match board_res.get() {
        Some(Ok(Some(detail))) => {
            if !can_edit_board_content(&detail.my_role) {
                adding_list.set(false);
                new_list_error.set(None);
                drag_state.set(None);
                card_drop_target.set(None);
                list_drop_target.set(None);
            }
            current_detail.set(Some(detail));
        }
        Some(Ok(None)) => {
            adding_list.set(false);
            current_detail.set(None);
        }
        Some(Err(err)) => {
            if is_unauthenticated_error(&err) {
                auth.set_user(None);
            }
            adding_list.set(false);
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

    let create_list_action = Action::new(|(board_id, name, position): &(Uuid, String, f64)| {
        let board_id = *board_id;
        let name = name.clone();
        let position = *position;
        async move { create_list(board_id, name, position).await }
    });

    let rename_list_action = Action::new(|(list_id, name): &(Uuid, String)| {
        let list_id = *list_id;
        let name = name.clone();
        async move { rename_list(list_id, name).await }
    });

    let delete_list_action = Action::new(|list_id: &Uuid| {
        let list_id = *list_id;
        async move { delete_list(list_id).await.map(|()| list_id) }
    });

    let create_card_action = Action::new(|(list_id, title, position): &(Uuid, String, f64)| {
        let list_id = *list_id;
        let title = title.clone();
        let position = *position;
        async move { create_card(list_id, title, position).await }
    });

    let update_card_action =
        Action::new(|(card_id, title, description): &(Uuid, String, String)| {
            let card_id = *card_id;
            let title = title.clone();
            let description = description.clone();
            async move { update_card(card_id, title, description).await }
        });

    let assign_card_action = Action::new(|(card_id, assignee_id): &(Uuid, Option<Uuid>)| {
        let card_id = *card_id;
        let assignee_id = *assignee_id;
        async move { assign_card(card_id, assignee_id).await }
    });

    let delete_card_action = Action::new(|card_id: &Uuid| {
        let card_id = *card_id;
        async move { delete_card(card_id).await.map(|()| card_id) }
    });

    let move_list_action = Action::new(|(list_id, position): &(Uuid, f64)| {
        let list_id = *list_id;
        let position = *position;
        async move { move_list(list_id, position).await }
    });

    let move_card_action = Action::new(|(card_id, list_id, position): &(Uuid, Uuid, f64)| {
        let card_id = *card_id;
        let list_id = *list_id;
        let position = *position;
        async move { move_card(card_id, list_id, position).await }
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

    Effect::new(move |_| {
        if let Some(result) = create_list_action.value().get() {
            create_list_action.clear();
            match result {
                Ok(list) => {
                    adding_list.set(false);
                    new_list_name.set(String::new());
                    new_list_error.set(None);
                    let list_name = list.name.clone();
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_created_list(detail, list);
                        }
                    });
                    toast.show_success(format!("List \"{list_name}\" berhasil ditambahkan"));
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
        if let Some(result) = rename_list_action.value().get() {
            rename_list_action.clear();
            renaming_list_id.set(None);
            match result {
                Ok(list) => {
                    let list_id = list.id;
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_renamed_list(detail, list);
                        }
                    });
                    let mut nonce = 0;
                    action_nonce.update(|n| {
                        *n += 1;
                        nonce = *n;
                    });
                    rename_success.set(Some((list_id, nonce)));
                    toast.show_success("Nama list berhasil diperbarui");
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
        if let Some(result) = delete_list_action.value().get() {
            delete_list_action.clear();
            deleting_list_id.set(None);
            match result {
                Ok(list_id) => {
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_deleted_list(detail, list_id);
                        }
                    });
                    toast.show_success("List berhasil dihapus");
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
        if let Some(result) = create_card_action.value().get() {
            create_card_action.clear();
            creating_card_list_id.set(None);
            match result {
                Ok(card) => {
                    let target_list_id = card.list_id;
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_created_card(detail, card);
                        }
                    });
                    let mut nonce = 0;
                    action_nonce.update(|n| {
                        *n += 1;
                        nonce = *n;
                    });
                    card_created.set(Some((target_list_id, nonce)));
                    toast.show_success("Card berhasil ditambahkan");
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
        if let Some(result) = update_card_action.value().get() {
            update_card_action.clear();
            match result {
                Ok(updated) => {
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_updated_card(detail, &updated);
                        }
                    });
                    card_res.try_update(|slot| {
                        if let Some(Some(((fetched_id, _), Ok(current)))) = slot
                            && *fetched_id == updated.id
                        {
                            *current = updated.clone();
                        }
                    });
                    card_save_nonce.update(|n| *n += 1);
                    toast.show_success("Card berhasil diperbarui");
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
        if let Some(result) = assign_card_action.value().get() {
            assign_card_action.clear();
            match result {
                Ok(summary) => {
                    let msg = summary.assignee.as_ref().map_or_else(
                        || "Penugasan card dilepas".to_string(),
                        |assignee| format!("Card ditugaskan ke {}", assignee.name),
                    );
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_assigned_card(detail, &summary);
                        }
                    });
                    card_res.try_update(|slot| {
                        if let Some(Some(((fetched_id, _), Ok(current)))) = slot
                            && *fetched_id == summary.id
                        {
                            current.assignee = summary.assignee.clone();
                        }
                    });
                    assignee_sync_nonce.update(|n| *n += 1);
                    toast.show_success(msg);
                }
                Err(err) => {
                    assignee_sync_nonce.update(|n| *n += 1);
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                }
            }
        }
    });

    Effect::new(move |_| {
        if let Some(result) = delete_card_action.value().get() {
            delete_card_action.clear();
            match result {
                Ok(deleted_id) => {
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_deleted_card(detail, deleted_id);
                        }
                    });
                    if selected_card_id.get_untracked() == Some(deleted_id) {
                        selected_card_id.set(None);
                    }
                    toast.show_success("Card berhasil dihapus");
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
        if let Some(result) = move_list_action.value().get() {
            move_list_action.clear();
            match result {
                Ok(list) => {
                    let list_id = list.id;
                    let position = list.position;
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_renamed_list(detail, list);
                            apply_moved_list(detail, list_id, position);
                        }
                    });
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                    board_res.refetch();
                }
            }
        }
    });

    Effect::new(move |_| {
        if let Some(result) = move_card_action.value().get() {
            move_card_action.clear();
            match result {
                Ok(card) => {
                    board_res.try_update(|slot| {
                        if let Some(Ok(Some(detail))) = slot {
                            apply_moved_card(detail, card.id, card.list_id, card.position);
                            apply_assigned_card(detail, &card);
                        }
                    });
                }
                Err(err) => {
                    if is_unauthenticated_error(&err) {
                        auth.set_user(None);
                    }
                    toast.show_server_error(&err);
                    board_res.refetch();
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

    let on_submit_new_list = move |ev: SubmitEvent| {
        ev.prevent_default();
        if create_list_action.pending().get_untracked() {
            return;
        }
        let Some(bid) = board_id_memo.get_untracked() else {
            return;
        };

        match validate_list_name(&new_list_name.get_untracked()) {
            Ok(trimmed) => {
                let last_pos = board_res.with_untracked(|slot| {
                    slot.as_ref()
                        .and_then(|res| res.as_ref().ok())
                        .and_then(|opt| opt.as_ref())
                        .and_then(|detail| detail.lists.last().map(|l| l.position))
                });
                let position = next_append_position(last_pos);
                new_list_error.set(None);
                create_list_action.clear();
                create_list_action.dispatch((bid, trimmed, position));
            }
            Err(err) => {
                new_list_error.set(Some(err));
            }
        }
    };

    let on_rename_list = Callback::new(move |(list_id, name): (Uuid, String)| {
        if renaming_list_id.get_untracked().is_some() {
            return;
        }
        renaming_list_id.set(Some(list_id));
        rename_list_action.clear();
        rename_list_action.dispatch((list_id, name));
    });

    let on_delete_list = Callback::new(move |list_id: Uuid| {
        if deleting_list_id.get_untracked().is_some() {
            return;
        }
        deleting_list_id.set(Some(list_id));
        delete_list_action.clear();
        delete_list_action.dispatch(list_id);
    });

    let on_create_card = Callback::new(move |(list_id, title, position): (Uuid, String, f64)| {
        if creating_card_list_id.get_untracked().is_some() {
            return;
        }
        creating_card_list_id.set(Some(list_id));
        create_card_action.clear();
        create_card_action.dispatch((list_id, title, position));
    });

    let on_open_card = Callback::new(move |card_id: Uuid| {
        card_open_nonce.update(|n| *n += 1);
        selected_card_id.set(Some(card_id));
    });

    let close_card_modal = Callback::new(move |()| {
        let busy = update_card_action.pending().get_untracked()
            || assign_card_action.pending().get_untracked()
            || delete_card_action.pending().get_untracked();
        if busy {
            return;
        }
        selected_card_id.set(None);
    });

    let retry_card_load = Callback::new(move |()| {
        if selected_card_id.get_untracked().is_some() {
            card_open_nonce.update(|n| *n += 1);
        }
    });

    let on_save_card = Callback::new(
        move |(card_id, title, description): (Uuid, String, String)| {
            if update_card_action.pending().get_untracked()
                || delete_card_action.pending().get_untracked()
            {
                return;
            }
            update_card_action.clear();
            update_card_action.dispatch((card_id, title, description));
        },
    );

    let on_assign_card = Callback::new(move |(card_id, assignee_id): (Uuid, Option<Uuid>)| {
        if assign_card_action.pending().get_untracked()
            || delete_card_action.pending().get_untracked()
        {
            return;
        }
        assign_card_action.clear();
        assign_card_action.dispatch((card_id, assignee_id));
    });

    let on_delete_card = Callback::new(move |card_id: Uuid| {
        if update_card_action.pending().get_untracked()
            || assign_card_action.pending().get_untracked()
            || delete_card_action.pending().get_untracked()
        {
            return;
        }
        delete_card_action.clear();
        delete_card_action.dispatch(card_id);
    });

    let clear_drag = move || {
        drag_state.set(None);
        card_drop_target.set(None);
        list_drop_target.set(None);
    };

    let on_drop_card = Callback::new(move |target: CardDropTarget| {
        let dragged = drag_state.get_untracked();
        clear_drag();
        let Some(DragState::Card { card_id }) = dragged else {
            return;
        };
        if move_card_action.pending().get_untracked() || move_list_action.pending().get_untracked()
        {
            return;
        }
        let next_pos = board_res.with_untracked(|slot| {
            let detail = slot.as_ref()?.as_ref().ok()?.as_ref()?;
            if !can_edit_board_content(&detail.my_role) {
                return None;
            }
            compute_card_drop_position(&detail.lists, card_id, target)
        });
        if let Some(position) = next_pos {
            board_res.try_update(|slot| {
                if let Some(Ok(Some(detail))) = slot {
                    apply_moved_card(detail, card_id, target.list_id, position);
                }
            });
            move_card_action.clear();
            move_card_action.dispatch((card_id, target.list_id, position));
        }
    });

    let on_drop_list = Callback::new(move |target: ListDropTarget| {
        let dragged = drag_state.get_untracked();
        clear_drag();
        let Some(DragState::List { list_id }) = dragged else {
            return;
        };
        if move_card_action.pending().get_untracked() || move_list_action.pending().get_untracked()
        {
            return;
        }
        let next_pos = board_res.with_untracked(|slot| {
            let detail = slot.as_ref()?.as_ref().ok()?.as_ref()?;
            if !can_edit_board_content(&detail.my_role) {
                return None;
            }
            compute_list_drop_position(&detail.lists, list_id, target)
        });
        if let Some(position) = next_pos {
            board_res.try_update(|slot| {
                if let Some(Ok(Some(detail))) = slot {
                    apply_moved_list(detail, list_id, position);
                }
            });
            move_list_action.clear();
            move_list_action.dispatch((list_id, position));
        }
    });

    let card_modal_open = Signal::derive(move || selected_card_id.get().is_some());
    let card_state_signal = Signal::derive(move || card_res.get().flatten());

    let my_role_signal =
        Signal::derive(move || current_detail.get().map(|d| d.my_role).unwrap_or_default());
    let members_signal =
        Signal::derive(move || current_detail.get().map(|d| d.members).unwrap_or_default());

    let ready_role = Signal::derive(move || {
        board_res
            .with(|slot| {
                slot.as_ref()
                    .and_then(|res| res.as_ref().ok())
                    .and_then(|opt| opt.as_ref())
                    .map(|detail| detail.my_role.clone())
            })
            .unwrap_or_default()
    });
    let ready_lists = Signal::derive(move || {
        board_res
            .with(|slot| {
                slot.as_ref()
                    .and_then(|res| res.as_ref().ok())
                    .and_then(|opt| opt.as_ref())
                    .map(|detail| detail.lists.clone())
            })
            .unwrap_or_default()
    });

    view! {
        <Title text="Board — TaskFlow" />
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
                <Show
                    when=move || {
                        let expected_id = board_id_memo.get();
                        board_res.with(|slot| {
                            matches!(
                                slot,
                                Some(Ok(Some(detail))) if Some(detail.board.id) == expected_id
                            )
                        })
                    }
                    fallback=move || {
                        board_res.get().map(|result| match result {
                            Ok(Some(_)) => ().into_any(),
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
                            }
                            .into_any(),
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
                                }
                                .into_any()
                            }
                        })
                    }
                >
                    {
                        view! {
                            <Title text=move || {
                                board_res
                                    .with(|slot| {
                                        slot.as_ref()
                                            .and_then(|res| res.as_ref().ok())
                                            .and_then(|opt| opt.as_ref())
                                            .map(|detail| {
                                                format!("{} — TaskFlow", detail.board.name)
                                            })
                                    })
                                    .unwrap_or_else(|| "Board — TaskFlow".to_string())
                            } />

                            <div class="space-y-4">
                                <div class="flex flex-wrap items-start justify-between gap-4">
                                    <div class="space-y-1 min-w-0">
                                        <div class="flex flex-wrap items-center gap-2">
                                            <h1 class="text-2xl font-semibold text-slate-900 wrap-break-word">
                                                {move || {
                                                    board_res
                                                        .with(|slot| {
                                                            slot.as_ref()
                                                                .and_then(|res| res.as_ref().ok())
                                                                .and_then(|opt| opt.as_ref())
                                                                .map(|detail| {
                                                                    detail.board.name.clone()
                                                                })
                                                        })
                                                        .unwrap_or_default()
                                                }}
                                            </h1>
                                            {move || {
                                                let role = ready_role.get();
                                                (!role.is_empty())
                                                    .then(|| view! { <RoleBadge role=role /> })
                                            }}
                                        </div>
                                        {move || {
                                            board_res
                                                .with(|slot| {
                                                    slot.as_ref()
                                                        .and_then(|res| res.as_ref().ok())
                                                        .and_then(|opt| opt.as_ref())
                                                        .and_then(|detail| {
                                                            detail.board.description.clone()
                                                        })
                                                })
                                                .map(|desc| {
                                                    view! {
                                                        <p class="text-sm text-slate-600 wrap-break-word">
                                                            {desc}
                                                        </p>
                                                    }
                                                })
                                        }}
                                    </div>

                                    <div class="flex flex-wrap items-center gap-2 shrink-0">
                                        <Button
                                            variant=ButtonVariant::Secondary
                                            on_click=move |_| members_modal_open.set(true)
                                        >
                                            "Anggota"
                                        </Button>

                                        <Show when=move || is_board_owner(&ready_role.get())>
                                            <Button
                                                variant=ButtonVariant::Secondary
                                                disabled=move || delete_board_action.pending().get()
                                                on_click=move |_| {
                                                    let (current_name, current_desc) = board_res
                                                        .with_untracked(|slot| {
                                                            slot.as_ref()
                                                                .and_then(|res| res.as_ref().ok())
                                                                .and_then(|opt| opt.as_ref())
                                                                .map(|detail| {
                                                                    (
                                                                        detail.board.name.clone(),
                                                                        detail
                                                                            .board
                                                                            .description
                                                                            .clone()
                                                                            .unwrap_or_default(),
                                                                    )
                                                                })
                                                        })
                                                        .unwrap_or_default();
                                                    edit_name.set(current_name);
                                                    edit_description.set(current_desc);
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
                                                    if delete_board_action.pending().get_untracked()
                                                    {
                                                        return;
                                                    }
                                                    let Some((bid, bname)) = board_res
                                                        .with_untracked(|slot| {
                                                            slot.as_ref()
                                                                .and_then(|res| res.as_ref().ok())
                                                                .and_then(|opt| opt.as_ref())
                                                                .map(|detail| {
                                                                    (
                                                                        detail.board.id,
                                                                        detail.board.name.clone(),
                                                                    )
                                                                })
                                                        })
                                                    else {
                                                        return;
                                                    };
                                                    let msg = delete_board_confirm_message(&bname);
                                                    if window()
                                                        .confirm_with_message(&msg)
                                                        .unwrap_or(false)
                                                    {
                                                        delete_board_action.clear();
                                                        delete_board_action.dispatch(bid);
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
                                        </Show>
                                    </div>
                                </div>

                                <div class="flex gap-4 overflow-x-auto items-start pb-4">
                                    <Show
                                        when=move || {
                                            !can_edit_board_content(&ready_role.get())
                                                && ready_lists.get().is_empty()
                                        }
                                    >
                                        <div class="w-full rounded-lg border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
                                            "Belum ada list di board ini."
                                        </div>
                                    </Show>

                                    <For
                                        each=move || ready_lists.get()
                                        key=|list| list.id
                                        children=move |initial_list| {
                                            let list_id = initial_list.id;
                                            let list_signal = Signal::derive(move || {
                                                board_res.with(|slot| {
                                                    slot.as_ref()
                                                        .and_then(|res| res.as_ref().ok())
                                                        .and_then(|opt| opt.as_ref())
                                                        .and_then(|detail| {
                                                            detail
                                                                .lists
                                                                .iter()
                                                                .find(|l| l.id == list_id)
                                                                .cloned()
                                                        })
                                                })
                                            });
                                            view! {
                                                <BoardColumn
                                                    list_id=list_id
                                                    list=list_signal
                                                    my_role=ready_role
                                                    renaming_list_id=renaming_list_id
                                                    deleting_list_id=deleting_list_id
                                                    creating_card_list_id=creating_card_list_id
                                                    rename_success=rename_success
                                                    card_created=card_created
                                                    drag_state=drag_state
                                                    card_drop_target=card_drop_target
                                                    list_drop_target=list_drop_target
                                                    on_rename_list=on_rename_list
                                                    on_delete_list=on_delete_list
                                                    on_create_card=on_create_card
                                                    on_open_card=on_open_card
                                                    on_drop_card=on_drop_card
                                                    on_drop_list=on_drop_list
                                                />
                                            }
                                        }
                                    />

                                    <Show when=move || can_edit_board_content(&ready_role.get())>
                                        <div class="w-72 shrink-0">
                                            <Show
                                                when=move || adding_list.get()
                                                fallback=move || {
                                                    view! {
                                                        <Button
                                                            variant=ButtonVariant::Secondary
                                                            class="w-full"
                                                            on_click=move |_| {
                                                                new_list_name.set(String::new());
                                                                new_list_error.set(None);
                                                                adding_list.set(true);
                                                            }
                                                        >
                                                            "+ Tambah list"
                                                        </Button>
                                                    }
                                                }
                                            >
                                                {
                                                    view! {
                                                        <form
                                                            class="bg-slate-200 rounded-lg p-3 space-y-2"
                                                            novalidate
                                                            on:submit=on_submit_new_list
                                                        >
                                                            <div>
                                                                <label
                                                                    for="new-list-name"
                                                                    class="block text-sm font-medium text-slate-700 mb-1"
                                                                >
                                                                    "Nama list"
                                                                </label>
                                                                <input
                                                                    id="new-list-name"
                                                                    node_ref=new_list_input_ref
                                                                    name="name"
                                                                    type="text"
                                                                    placeholder="Mis. To Do"
                                                                    class=move || {
                                                                        input_class(
                                                                            new_list_error
                                                                                .get()
                                                                                .is_some(),
                                                                        )
                                                                    }
                                                                    prop:value=move || new_list_name.get()
                                                                    on:input=move |ev| {
                                                                        new_list_name
                                                                            .set(event_target_value(&ev));
                                                                        new_list_error.set(None);
                                                                    }
                                                                    on:keydown=move |ev: KeyboardEvent| {
                                                                        if ev.key() == "Escape"
                                                                            && !create_list_action
                                                                                .pending()
                                                                                .get_untracked()
                                                                        {
                                                                            adding_list.set(false);
                                                                            new_list_error.set(None);
                                                                        }
                                                                    }
                                                                />
                                                                <Show when=move || {
                                                                    new_list_error.get().is_some()
                                                                }>
                                                                    <p class="mt-1 text-xs text-danger-600">
                                                                        {move || {
                                                                            new_list_error
                                                                                .get()
                                                                                .unwrap_or_default()
                                                                        }}
                                                                    </p>
                                                                </Show>
                                                            </div>
                                                            <div class="flex items-center gap-2">
                                                                <Button
                                                                    button_type="submit"
                                                                    disabled=move || {
                                                                        create_list_action
                                                                            .pending()
                                                                            .get()
                                                                    }
                                                                >
                                                                    {move || {
                                                                        if create_list_action
                                                                            .pending()
                                                                            .get()
                                                                        {
                                                                            "Menyimpan…"
                                                                        } else {
                                                                            "Tambah List"
                                                                        }
                                                                    }}
                                                                </Button>
                                                                <Button
                                                                    variant=ButtonVariant::Secondary
                                                                    disabled=move || {
                                                                        create_list_action
                                                                            .pending()
                                                                            .get()
                                                                    }
                                                                    on_click=move |_| {
                                                                        adding_list.set(false);
                                                                        new_list_error.set(None);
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
                                        </div>
                                    </Show>
                                </div>
                            </div>
                        }
                        .into_any()
                    }
                </Show>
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

        <CardModal
            open=card_modal_open
            card_id=selected_card_id
            open_nonce=card_open_nonce
            save_nonce=card_save_nonce
            assignee_sync_nonce=assignee_sync_nonce
            card_state=card_state_signal
            my_role=my_role_signal
            members=members_signal
            save_pending=update_card_action.pending()
            assign_pending=assign_card_action.pending()
            delete_pending=delete_card_action.pending()
            on_close=close_card_modal
            on_retry=retry_card_load
            on_save=on_save_card
            on_assign=on_assign_card
            on_delete=on_delete_card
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

    use super::{
        apply_assigned_card, apply_created_card, apply_created_list, apply_deleted_card,
        apply_deleted_list, apply_moved_card, apply_moved_list, apply_renamed_list,
        apply_updated_card, delete_board_confirm_message, parse_board_id,
    };
    use crate::models::{BoardDetail, BoardInfo, CardDetail, CardSummary, ListDto, UserRef};

    fn sample_board_detail() -> BoardDetail {
        BoardDetail {
            board: BoardInfo {
                id: Uuid::from_u128(1),
                name: "Proyek Q1".to_string(),
                description: None,
            },
            my_role: "owner".to_string(),
            members: Vec::new(),
            lists: Vec::new(),
        }
    }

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

    #[test]
    fn applies_list_and_card_mutations_to_board_detail_in_order() {
        let mut detail = sample_board_detail();
        let board_id = detail.board.id;
        let list_a = Uuid::from_u128(10);
        let list_b = Uuid::from_u128(20);

        apply_created_list(
            &mut detail,
            ListDto {
                id: list_b,
                board_id,
                name: "Doing".to_string(),
                position: 2048.0,
            },
        );
        apply_created_list(
            &mut detail,
            ListDto {
                id: list_a,
                board_id,
                name: "To Do".to_string(),
                position: 1024.0,
            },
        );
        assert_eq!(detail.lists.len(), 2);
        assert_eq!(detail.lists[0].id, list_a);
        assert_eq!(detail.lists[1].id, list_b);

        apply_renamed_list(
            &mut detail,
            ListDto {
                id: list_a,
                board_id,
                name: "Antrean".to_string(),
                position: 1024.0,
            },
        );
        assert_eq!(detail.lists[0].name, "Antrean");

        let card_1 = Uuid::from_u128(100);
        let card_2 = Uuid::from_u128(200);
        apply_created_card(
            &mut detail,
            CardSummary {
                id: card_2,
                list_id: list_a,
                title: "Kedua".to_string(),
                position: 2048.0,
                assignee: None,
                comment_count: 0,
            },
        );
        apply_created_card(
            &mut detail,
            CardSummary {
                id: card_1,
                list_id: list_a,
                title: "Pertama".to_string(),
                position: 1024.0,
                assignee: None,
                comment_count: 0,
            },
        );
        assert_eq!(detail.lists[0].cards.len(), 2);
        assert_eq!(detail.lists[0].cards[0].id, card_1);
        assert_eq!(detail.lists[0].cards[1].id, card_2);

        apply_deleted_list(&mut detail, list_a);
        assert_eq!(detail.lists.len(), 1);
        assert_eq!(detail.lists[0].id, list_b);
    }

    #[test]
    fn applies_card_update_assign_and_delete_mutations_to_board_detail() {
        let mut detail = sample_board_detail();
        let board_id = detail.board.id;
        let list_id = Uuid::from_u128(10);
        let card_id = Uuid::from_u128(100);
        let author = UserRef {
            id: Uuid::from_u128(1),
            name: "Ani".to_string(),
        };
        let assignee = UserRef {
            id: Uuid::from_u128(2),
            name: "Budi".to_string(),
        };

        apply_created_list(
            &mut detail,
            ListDto {
                id: list_id,
                board_id,
                name: "To Do".to_string(),
                position: 1024.0,
            },
        );
        apply_created_card(
            &mut detail,
            CardSummary {
                id: card_id,
                list_id,
                title: "Judul awal".to_string(),
                position: 1024.0,
                assignee: None,
                comment_count: 3,
            },
        );

        let now = chrono::Utc::now();
        apply_updated_card(
            &mut detail,
            &CardDetail {
                id: card_id,
                board_id,
                list_id,
                title: "Judul baru".to_string(),
                description: "Deskripsi baru".to_string(),
                position: 1024.0,
                assignee: Some(assignee.clone()),
                created_by: author,
                created_at: now,
                updated_at: now,
                comments: Vec::new(),
            },
        );
        assert_eq!(detail.lists[0].cards[0].title, "Judul baru");
        assert_eq!(detail.lists[0].cards[0].assignee, Some(assignee));
        // Existing comment_count stays intact even if CardDetail.comments is empty before T-040.
        assert_eq!(detail.lists[0].cards[0].comment_count, 3);

        apply_assigned_card(
            &mut detail,
            &CardSummary {
                id: card_id,
                list_id,
                title: "Judul baru".to_string(),
                position: 1024.0,
                assignee: None,
                comment_count: 3,
            },
        );
        assert_eq!(detail.lists[0].cards[0].assignee, None);

        apply_deleted_card(&mut detail, card_id);
        assert!(detail.lists[0].cards.is_empty());
    }

    #[test]
    fn applies_list_and_card_moves_across_and_within_lists() {
        let mut detail = sample_board_detail();
        let board_id = detail.board.id;
        let list_a = Uuid::from_u128(10);
        let list_b = Uuid::from_u128(20);
        let card_1 = Uuid::from_u128(100);
        let card_2 = Uuid::from_u128(200);

        apply_created_list(
            &mut detail,
            ListDto {
                id: list_a,
                board_id,
                name: "To Do".to_string(),
                position: 1024.0,
            },
        );
        apply_created_list(
            &mut detail,
            ListDto {
                id: list_b,
                board_id,
                name: "Doing".to_string(),
                position: 2048.0,
            },
        );
        apply_created_card(
            &mut detail,
            CardSummary {
                id: card_1,
                list_id: list_a,
                title: "Satu".to_string(),
                position: 1024.0,
                assignee: None,
                comment_count: 1,
            },
        );
        apply_created_card(
            &mut detail,
            CardSummary {
                id: card_2,
                list_id: list_a,
                title: "Dua".to_string(),
                position: 2048.0,
                assignee: None,
                comment_count: 0,
            },
        );

        // Reorder cards within the same list.
        apply_moved_card(&mut detail, card_2, list_a, 0.0);
        assert_eq!(detail.lists[0].cards[0].id, card_2);
        assert_eq!(detail.lists[0].cards[1].id, card_1);

        // Move card across lists.
        apply_moved_card(&mut detail, card_1, list_b, 1024.0);
        assert_eq!(detail.lists[0].cards.len(), 1);
        assert_eq!(detail.lists[1].cards.len(), 1);
        assert_eq!(detail.lists[1].cards[0].id, card_1);
        assert_eq!(detail.lists[1].cards[0].list_id, list_b);
        assert_eq!(detail.lists[1].cards[0].position, 1024.0);

        // Moving to a nonexistent list leaves state intact.
        apply_moved_card(&mut detail, card_2, Uuid::from_u128(999), 512.0);
        assert_eq!(detail.lists[0].cards.len(), 1);
        assert_eq!(detail.lists[0].cards[0].id, card_2);

        // Reorder lists.
        apply_moved_list(&mut detail, list_b, 0.0);
        assert_eq!(detail.lists[0].id, list_b);
        assert_eq!(detail.lists[1].id, list_a);
    }
}

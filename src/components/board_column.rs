use leptos::{
    ev::{DragEvent, KeyboardEvent, SubmitEvent},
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

/// Active HTML5 drag operation inside a board page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragState {
    Card { card_id: Uuid },
    List { list_id: Uuid },
}

/// Insertion side relative to a hovered card or list column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlacement {
    Before,
    After,
}

/// Active drop target for a dragged card (`anchor_card_id: None` appends to the column end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardDropTarget {
    pub list_id: Uuid,
    pub anchor_card_id: Option<Uuid>,
    pub placement: DropPlacement,
}

/// Active drop target for a dragged list column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListDropTarget {
    pub anchor_list_id: Uuid,
    pub placement: DropPlacement,
}

/// Computes a new `DOUBLE PRECISION` position from optional neighboring positions per `ARCHITECTURE.md` §5.4.
pub fn compute_position(prev: Option<f64>, next: Option<f64>) -> f64 {
    match (
        prev.filter(|pos| pos.is_finite()),
        next.filter(|pos| pos.is_finite()),
    ) {
        (Some(p), Some(n)) => {
            let sum = p + n;
            if sum.is_finite() {
                sum / 2.0
            } else {
                (p / 2.0) + (n / 2.0)
            }
        }
        (Some(p), None) => p + POSITION_STEP,
        (None, Some(n)) => n - POSITION_STEP,
        (None, None) => POSITION_STEP,
    }
}

/// Computes the position for an item appended to a list or board (`last + 1024`, or `1024` if empty).
pub fn next_append_position(last_position: Option<f64>) -> f64 {
    compute_position(last_position, None)
}

/// Determines whether `cursor` falls in the leading (`Before`) or trailing (`After`) half of an element span.
pub fn placement_from_bounds(cursor: f64, start: f64, size: f64) -> DropPlacement {
    if size <= 0.0 || !cursor.is_finite() || !start.is_finite() || !size.is_finite() {
        return DropPlacement::After;
    }
    if cursor < start + (size / 2.0) {
        DropPlacement::Before
    } else {
        DropPlacement::After
    }
}

/// Computes the target position for dropping `card_id` into `lists`, returning `None` for no-op drops.
pub fn compute_card_drop_position(
    lists: &[BoardList],
    card_id: Uuid,
    target: CardDropTarget,
) -> Option<f64> {
    let target_list = lists.iter().find(|l| l.id == target.list_id)?;
    let old_idx = target_list.cards.iter().position(|c| c.id == card_id);
    let remaining: Vec<f64> = target_list
        .cards
        .iter()
        .filter(|c| c.id != card_id)
        .map(|c| c.position)
        .collect();
    let remaining_ids: Vec<Uuid> = target_list
        .cards
        .iter()
        .filter(|c| c.id != card_id)
        .map(|c| c.id)
        .collect();

    let insert_idx = match target.anchor_card_id {
        Some(anchor_id) if anchor_id == card_id => return None,
        Some(anchor_id) => match remaining_ids.iter().position(|id| *id == anchor_id) {
            Some(anchor_idx) => match target.placement {
                DropPlacement::Before => anchor_idx,
                DropPlacement::After => anchor_idx + 1,
            },
            None => remaining.len(),
        },
        None => remaining.len(),
    };

    if old_idx == Some(insert_idx) {
        return None;
    }

    let prev = insert_idx
        .checked_sub(1)
        .and_then(|idx| remaining.get(idx).copied());
    let next = remaining.get(insert_idx).copied();
    Some(compute_position(prev, next))
}

/// Computes the target position for dropping `list_id` relative to another list, returning `None` for no-op drops.
pub fn compute_list_drop_position(
    lists: &[BoardList],
    list_id: Uuid,
    target: ListDropTarget,
) -> Option<f64> {
    if target.anchor_list_id == list_id {
        return None;
    }
    let old_idx = lists.iter().position(|l| l.id == list_id)?;
    let remaining_ids: Vec<Uuid> = lists
        .iter()
        .filter(|l| l.id != list_id)
        .map(|l| l.id)
        .collect();
    let remaining_positions: Vec<f64> = lists
        .iter()
        .filter(|l| l.id != list_id)
        .map(|l| l.position)
        .collect();

    let anchor_idx = remaining_ids
        .iter()
        .position(|id| *id == target.anchor_list_id)?;
    let insert_idx = match target.placement {
        DropPlacement::Before => anchor_idx,
        DropPlacement::After => anchor_idx + 1,
    };

    if old_idx == insert_idx {
        return None;
    }

    let prev = insert_idx
        .checked_sub(1)
        .and_then(|idx| remaining_positions.get(idx).copied());
    let next = remaining_positions.get(insert_idx).copied();
    Some(compute_position(prev, next))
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
    drag_state: RwSignal<Option<DragState>>,
    card_drop_target: RwSignal<Option<CardDropTarget>>,
    list_drop_target: RwSignal<Option<ListDropTarget>>,
    #[prop(into)] on_rename_list: Callback<(Uuid, String)>,
    #[prop(into)] on_delete_list: Callback<Uuid>,
    #[prop(into)] on_create_card: Callback<(Uuid, String, f64)>,
    #[prop(into)] on_open_card: Callback<Uuid>,
    #[prop(into)] on_drop_card: Callback<CardDropTarget>,
    #[prop(into)] on_drop_list: Callback<ListDropTarget>,
) -> impl IntoView {
    let column_ref = NodeRef::<html::Section>::new();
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

    let can_drag = Signal::derive(can_edit);
    let column_draggable = move || can_edit() && !renaming.get() && !adding_card.get();
    let is_list_dragging = move || {
        matches!(
            drag_state.get(),
            Some(DragState::List { list_id: id }) if id == list_id
        )
    };
    let is_column_drop_target = move || {
        let is_card_append_target = matches!(
            card_drop_target.get(),
            Some(target) if target.list_id == list_id && target.anchor_card_id.is_none()
        );
        let is_list_target = matches!(
            list_drop_target.get(),
            Some(target) if target.anchor_list_id == list_id
        );
        is_card_append_target || is_list_target
    };
    let column_class = move || {
        let mut class =
            "w-72 shrink-0 bg-slate-200 rounded-lg p-3 flex flex-col space-y-2".to_string();
        if is_list_dragging() {
            class.push_str(" opacity-50");
        }
        if is_column_drop_target() {
            class.push_str(" ring-2 ring-primary-500");
        }
        class
    };

    let on_dragstart = move |ev: DragEvent| {
        if !can_edit_board_content(&my_role.get_untracked())
            || renaming.get_untracked()
            || adding_card.get_untracked()
            || matches!(drag_state.get_untracked(), Some(DragState::Card { .. }))
        {
            ev.prevent_default();
            return;
        }
        // Setting text/plain data is mandatory in Firefox to initiate HTML5 drag-and-drop.
        if let Some(dt) = ev.data_transfer() {
            dt.set_effect_allowed("move");
            let _ = dt.set_data("text/plain", &format!("list:{list_id}"));
        }
        card_drop_target.set(None);
        list_drop_target.set(None);
        drag_state.set(Some(DragState::List { list_id }));
    };

    let on_dragover = move |ev: DragEvent| {
        if !can_edit_board_content(&my_role.get_untracked()) {
            return;
        }
        match drag_state.get_untracked() {
            Some(DragState::Card { .. }) => {
                ev.prevent_default();
                if let Some(dt) = ev.data_transfer() {
                    dt.set_drop_effect("move");
                }
                list_drop_target.set(None);
                let next_target = CardDropTarget {
                    list_id,
                    anchor_card_id: None,
                    placement: DropPlacement::After,
                };
                if card_drop_target.get_untracked() != Some(next_target) {
                    card_drop_target.set(Some(next_target));
                }
            }
            Some(DragState::List {
                list_id: dragged_id,
            }) => {
                ev.prevent_default();
                if let Some(dt) = ev.data_transfer() {
                    dt.set_drop_effect("move");
                }
                card_drop_target.set(None);
                if dragged_id == list_id {
                    list_drop_target.set(None);
                    return;
                }
                let placement = column_ref
                    .get_untracked()
                    .map(|el| {
                        let rect = el.get_bounding_client_rect();
                        placement_from_bounds(ev.client_x() as f64, rect.x(), rect.width())
                    })
                    .unwrap_or(DropPlacement::After);
                let next_target = ListDropTarget {
                    anchor_list_id: list_id,
                    placement,
                };
                if list_drop_target.get_untracked() != Some(next_target) {
                    list_drop_target.set(Some(next_target));
                }
            }
            None => {}
        }
    };

    let on_drop = move |ev: DragEvent| {
        if !can_edit_board_content(&my_role.get_untracked()) {
            return;
        }
        match drag_state.get_untracked() {
            Some(DragState::Card { .. }) => {
                ev.prevent_default();
                on_drop_card.run(CardDropTarget {
                    list_id,
                    anchor_card_id: None,
                    placement: DropPlacement::After,
                });
            }
            Some(DragState::List {
                list_id: dragged_id,
            }) => {
                ev.prevent_default();
                if dragged_id == list_id {
                    drag_state.set(None);
                    card_drop_target.set(None);
                    list_drop_target.set(None);
                    return;
                }
                let placement = column_ref
                    .get_untracked()
                    .map(|el| {
                        let rect = el.get_bounding_client_rect();
                        placement_from_bounds(ev.client_x() as f64, rect.x(), rect.width())
                    })
                    .unwrap_or(DropPlacement::After);
                on_drop_list.run(ListDropTarget {
                    anchor_list_id: list_id,
                    placement,
                });
            }
            None => {}
        }
    };

    let on_dragend = move |_| {
        drag_state.set(None);
        card_drop_target.set(None);
        list_drop_target.set(None);
    };

    view! {
        <section
            node_ref=column_ref
            aria-label=move || list.get().map(|l| l.name).unwrap_or_default()
            draggable=move || if column_draggable() { "true" } else { "false" }
            class=column_class
            on:dragstart=on_dragstart
            on:dragover=on_dragover
            on:drop=on_drop
            on:dragend=on_dragend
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
                                        // Use a direct button instead of ButtonVariant::Icon so the base recipe's
                                        // slate hover classes cannot override danger hover in Tailwind CSS order.
                                        <button
                                            type="button"
                                            class="rounded-md p-2 text-slate-600 hover:bg-danger-100 hover:text-danger-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
                                            disabled=header_busy
                                            aria-label="Hapus list"
                                            on:click=move |_| {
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
                                        </button>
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
                        children=move |card| {
                            view! {
                                <CardItem
                                    card=card
                                    list_id=list_id
                                    can_drag=can_drag
                                    drag_state=drag_state
                                    card_drop_target=card_drop_target
                                    list_drop_target=list_drop_target
                                    on_open=on_open_card
                                    on_drop_card=on_drop_card
                                />
                            }
                        }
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
    use uuid::Uuid;

    use super::{
        CardDropTarget, DropPlacement, ListDropTarget, POSITION_STEP, can_delete_list,
        can_edit_board_content, compute_card_drop_position, compute_list_drop_position,
        compute_position, delete_list_confirm_message, next_append_position, placement_from_bounds,
        validate_card_title, validate_list_name,
    };
    use crate::models::{BoardList, CardSummary};

    fn sample_card(id: u128, list_id: u128, position: f64) -> CardSummary {
        CardSummary {
            id: Uuid::from_u128(id),
            list_id: Uuid::from_u128(list_id),
            title: format!("Card {id}"),
            position,
            assignee: None,
            comment_count: 0,
        }
    }

    fn sample_list(id: u128, position: f64, cards: Vec<CardSummary>) -> BoardList {
        BoardList {
            id: Uuid::from_u128(id),
            name: format!("List {id}"),
            position,
            cards,
        }
    }

    #[test]
    fn compute_position_handles_empty_edges_middle_and_edge_cases() {
        assert_eq!(compute_position(None, None), POSITION_STEP);
        assert_eq!(compute_position(None, Some(1024.0)), 0.0);
        assert_eq!(compute_position(None, Some(0.0)), -1024.0);
        assert_eq!(compute_position(None, Some(512.0)), -512.0);
        assert_eq!(compute_position(Some(1024.0), None), 2048.0);
        assert_eq!(compute_position(Some(-1024.0), None), 0.0);

        assert_eq!(compute_position(Some(1024.0), Some(2048.0)), 1536.0);
        assert_eq!(compute_position(Some(1024.0), Some(1025.0)), 1024.5);
        assert_eq!(compute_position(Some(-2048.0), Some(-1024.0)), -1536.0);
        assert_eq!(compute_position(Some(-500.0), Some(500.0)), 0.0);
        assert_eq!(compute_position(Some(1024.0), Some(1024.0)), 1024.0);
        assert_eq!(compute_position(Some(2048.0), Some(1024.0)), 1536.0);

        assert_eq!(compute_position(Some(f64::NAN), None), POSITION_STEP);
        assert_eq!(compute_position(None, Some(f64::INFINITY)), POSITION_STEP);
        assert_eq!(
            compute_position(Some(f64::NAN), Some(f64::INFINITY)),
            POSITION_STEP
        );
        assert_eq!(compute_position(Some(f64::NEG_INFINITY), Some(1024.0)), 0.0);
        assert_eq!(compute_position(Some(2048.0), Some(f64::NAN)), 3072.0);

        let max_after = compute_position(Some(f64::MAX), None);
        assert!(max_after.is_finite());
        assert_eq!(max_after, f64::MAX);

        let min_before = compute_position(None, Some(f64::MIN));
        assert!(min_before.is_finite());
        assert_eq!(min_before, f64::MIN);

        let max_mid = compute_position(Some(f64::MAX), Some(f64::MAX));
        assert!(max_mid.is_finite());
        assert_eq!(max_mid, f64::MAX);

        let opposite_mid = compute_position(Some(f64::MIN), Some(f64::MAX));
        assert!(opposite_mid.is_finite());
        assert_eq!(opposite_mid, 0.0);
    }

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
    fn placement_from_bounds_splits_element_at_midpoint() {
        assert_eq!(
            placement_from_bounds(100.0, 100.0, 80.0),
            DropPlacement::Before
        );
        assert_eq!(
            placement_from_bounds(139.9, 100.0, 80.0),
            DropPlacement::Before
        );
        assert_eq!(
            placement_from_bounds(140.0, 100.0, 80.0),
            DropPlacement::After
        );
        assert_eq!(
            placement_from_bounds(180.0, 100.0, 80.0),
            DropPlacement::After
        );
        assert_eq!(
            placement_from_bounds(100.0, 100.0, 0.0),
            DropPlacement::After
        );
        assert_eq!(
            placement_from_bounds(f64::NAN, 100.0, 80.0),
            DropPlacement::After
        );
    }

    #[test]
    fn compute_card_drop_position_handles_reorder_cross_list_and_no_ops() {
        let list_a = sample_list(
            1,
            1024.0,
            vec![
                sample_card(10, 1, 1024.0),
                sample_card(20, 1, 2048.0),
                sample_card(30, 1, 3072.0),
            ],
        );
        let list_b = sample_list(2, 2048.0, Vec::new());
        let list_c = sample_list(
            3,
            3072.0,
            vec![sample_card(40, 3, 1024.0), sample_card(50, 3, 2048.0)],
        );
        let lists = vec![list_a, list_b, list_c];

        // No-op: self, already before next, already after prev, already at bottom.
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: Some(Uuid::from_u128(10)),
                    placement: DropPlacement::Before,
                }
            ),
            None
        );
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: Some(Uuid::from_u128(20)),
                    placement: DropPlacement::Before,
                }
            ),
            None
        );
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(20),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: Some(Uuid::from_u128(10)),
                    placement: DropPlacement::After,
                }
            ),
            None
        );
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(30),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: None,
                    placement: DropPlacement::After,
                }
            ),
            None
        );

        // Move card 10 between 20 and 30.
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: Some(Uuid::from_u128(30)),
                    placement: DropPlacement::Before,
                }
            ),
            Some(2560.0)
        );
        // Move card 30 before card 10 (top edge).
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(30),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: Some(Uuid::from_u128(10)),
                    placement: DropPlacement::Before,
                }
            ),
            Some(0.0)
        );
        // Move card 10 to bottom of list A.
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(1),
                    anchor_card_id: None,
                    placement: DropPlacement::After,
                }
            ),
            Some(4096.0)
        );
        // Move card 10 to empty list B.
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(2),
                    anchor_card_id: None,
                    placement: DropPlacement::After,
                }
            ),
            Some(1024.0)
        );
        // Move card 10 to top, middle, and bottom of non-empty list C.
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(3),
                    anchor_card_id: Some(Uuid::from_u128(40)),
                    placement: DropPlacement::Before,
                }
            ),
            Some(0.0)
        );
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(3),
                    anchor_card_id: Some(Uuid::from_u128(40)),
                    placement: DropPlacement::After,
                }
            ),
            Some(1536.0)
        );
        assert_eq!(
            compute_card_drop_position(
                &lists,
                Uuid::from_u128(10),
                CardDropTarget {
                    list_id: Uuid::from_u128(3),
                    anchor_card_id: None,
                    placement: DropPlacement::After,
                }
            ),
            Some(3072.0)
        );
    }

    #[test]
    fn compute_list_drop_position_handles_reorder_and_no_ops() {
        let lists = vec![
            sample_list(1, 1024.0, Vec::new()),
            sample_list(2, 2048.0, Vec::new()),
            sample_list(3, 3072.0, Vec::new()),
        ];

        assert_eq!(
            compute_list_drop_position(
                &lists,
                Uuid::from_u128(1),
                ListDropTarget {
                    anchor_list_id: Uuid::from_u128(1),
                    placement: DropPlacement::After,
                }
            ),
            None
        );
        assert_eq!(
            compute_list_drop_position(
                &lists,
                Uuid::from_u128(1),
                ListDropTarget {
                    anchor_list_id: Uuid::from_u128(2),
                    placement: DropPlacement::Before,
                }
            ),
            None
        );
        assert_eq!(
            compute_list_drop_position(
                &lists,
                Uuid::from_u128(1),
                ListDropTarget {
                    anchor_list_id: Uuid::from_u128(3),
                    placement: DropPlacement::Before,
                }
            ),
            Some(2560.0)
        );
        assert_eq!(
            compute_list_drop_position(
                &lists,
                Uuid::from_u128(3),
                ListDropTarget {
                    anchor_list_id: Uuid::from_u128(1),
                    placement: DropPlacement::Before,
                }
            ),
            Some(0.0)
        );
        assert_eq!(
            compute_list_drop_position(
                &lists,
                Uuid::from_u128(1),
                ListDropTarget {
                    anchor_list_id: Uuid::from_u128(3),
                    placement: DropPlacement::After,
                }
            ),
            Some(4096.0)
        );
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

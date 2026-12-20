use leptos::{ev::DragEvent, html, prelude::*};
use uuid::Uuid;

use crate::{
    components::board_column::{
        CardDropTarget, DragState, DropPlacement, ListDropTarget, placement_from_bounds,
    },
    models::CardSummary,
};

/// Extracts 1–2 uppercase initials from a user's display name for card assignee avatars.
pub fn user_initials(name: &str) -> String {
    let mut initials = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2);
    match (initials.next(), initials.next()) {
        (Some(first), Some(second)) => format!("{}{}", first.to_uppercase(), second.to_uppercase()),
        (Some(first), None) => first.to_uppercase().to_string(),
        _ => "?".to_string(),
    }
}

/// Task card summary item rendered inside a board list column per `DESIGN.md` §7.
#[component]
pub fn CardItem(
    card: CardSummary,
    list_id: Uuid,
    #[prop(into)] can_drag: Signal<bool>,
    drag_state: RwSignal<Option<DragState>>,
    card_drop_target: RwSignal<Option<CardDropTarget>>,
    list_drop_target: RwSignal<Option<ListDropTarget>>,
    #[prop(into)] on_open: Callback<Uuid>,
    #[prop(into)] on_drop_card: Callback<CardDropTarget>,
) -> impl IntoView {
    let card_id = card.id;
    let comment_label = format!("{} komentar", card.comment_count);
    let card_button_ref = NodeRef::<html::Button>::new();

    let is_dragging = move || {
        matches!(
            drag_state.get(),
            Some(DragState::Card { card_id: id, .. }) if id == card_id
        )
    };
    let is_drop_target = move || {
        matches!(
            card_drop_target.get(),
            Some(target) if target.list_id == list_id && target.anchor_card_id == Some(card_id)
        )
    };

    let card_class = move || {
        let mut class = "block w-full text-left rounded-lg bg-white p-3 shadow-xs border border-slate-200 hover:border-slate-300 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden cursor-pointer".to_string();
        if is_dragging() {
            class.push_str(" opacity-50");
        }
        if is_drop_target() {
            class.push_str(" ring-2 ring-primary-500");
        }
        class
    };

    let on_dragstart = move |ev: DragEvent| {
        if !can_drag.get_untracked() {
            ev.prevent_default();
            return;
        }
        ev.stop_propagation();
        // Setting text/plain data is mandatory in Firefox to initiate HTML5 drag-and-drop.
        if let Some(dt) = ev.data_transfer() {
            dt.set_effect_allowed("move");
            let _ = dt.set_data("text/plain", &format!("card:{card_id}"));
        }
        list_drop_target.set(None);
        card_drop_target.set(None);
        drag_state.set(Some(DragState::Card { card_id }));
    };

    let on_dragover = move |ev: DragEvent| {
        if !can_drag.get_untracked() {
            return;
        }
        let Some(DragState::Card {
            card_id: dragged_id,
            ..
        }) = drag_state.get_untracked()
        else {
            return;
        };
        ev.prevent_default();
        ev.stop_propagation();
        if let Some(dt) = ev.data_transfer() {
            dt.set_drop_effect("move");
        }
        list_drop_target.set(None);
        if dragged_id == card_id {
            card_drop_target.set(None);
            return;
        }
        let placement = card_button_ref
            .get_untracked()
            .map(|el| {
                let rect = el.get_bounding_client_rect();
                placement_from_bounds(ev.client_y() as f64, rect.y(), rect.height())
            })
            .unwrap_or(DropPlacement::After);
        let next_target = CardDropTarget {
            list_id,
            anchor_card_id: Some(card_id),
            placement,
        };
        if card_drop_target.get_untracked() != Some(next_target) {
            card_drop_target.set(Some(next_target));
        }
    };

    let on_drop = move |ev: DragEvent| {
        if !can_drag.get_untracked() {
            return;
        }
        let Some(DragState::Card {
            card_id: dragged_id,
            ..
        }) = drag_state.get_untracked()
        else {
            return;
        };
        ev.prevent_default();
        ev.stop_propagation();
        if dragged_id == card_id {
            drag_state.set(None);
            card_drop_target.set(None);
            list_drop_target.set(None);
            return;
        }
        let placement = card_button_ref
            .get_untracked()
            .map(|el| {
                let rect = el.get_bounding_client_rect();
                placement_from_bounds(ev.client_y() as f64, rect.y(), rect.height())
            })
            .unwrap_or(DropPlacement::After);
        on_drop_card.run(CardDropTarget {
            list_id,
            anchor_card_id: Some(card_id),
            placement,
        });
    };

    let on_dragend = move |_| {
        drag_state.set(None);
        card_drop_target.set(None);
        list_drop_target.set(None);
    };

    view! {
        <button
            type="button"
            node_ref=card_button_ref
            draggable=move || if can_drag.get() { "true" } else { "false" }
            class=card_class
            on:click=move |_| on_open.run(card_id)
            on:dragstart=on_dragstart
            on:dragover=on_dragover
            on:drop=on_drop
            on:dragend=on_dragend
        >
            <span class="block text-sm font-medium text-slate-900 wrap-break-word">{card.title}</span>
            <span class="mt-2 flex items-center gap-2 text-xs text-slate-500">
                <span
                    class="inline-flex items-center gap-1"
                    title=comment_label.clone()
                    aria-label=comment_label
                >
                    <svg
                        xmlns="http://www.w3.org/2000/svg"
                        fill="none"
                        viewBox="0 0 24 24"
                        stroke-width="1.5"
                        stroke="currentColor"
                        class="h-5 w-5 shrink-0"
                        aria-hidden="true"
                    >
                        <path
                            stroke-linecap="round"
                            stroke-linejoin="round"
                            d="M7.5 8.25h9m-9 3H12m-9.75 1.51c0 1.6 1.123 2.994 2.707 3.227 1.129.166 2.27.293 3.423.379.35.026.67.21.865.501L12 21l2.755-4.133a1.14 1.14 0 0 1 .865-.501 48.172 48.172 0 0 0 3.423-.379c1.584-.233 2.707-1.626 2.707-3.228V6.741c0-1.602-1.123-2.995-2.707-3.228A48.394 48.394 0 0 0 12 3c-2.392 0-4.744.175-7.043.513C3.373 3.746 2.25 5.14 2.25 6.741v6.018Z"
                        />
                    </svg>
                    <span>{card.comment_count}</span>
                </span>

                {card.assignee.map(|assignee| {
                    let initials = user_initials(&assignee.name);
                    let aria_label = format!("Ditugaskan ke {}", assignee.name);
                    view! {
                        <span
                            class="ml-auto inline-flex h-6 w-6 items-center justify-center rounded-full bg-primary-100 text-xs font-medium text-primary-700 shrink-0"
                            title=assignee.name
                            aria-label=aria_label
                        >
                            {initials}
                        </span>
                    }
                })}
            </span>
        </button>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::user_initials;

    #[test]
    fn extracts_one_or_two_uppercase_initials_from_names() {
        assert_eq!(user_initials("Ani"), "A");
        assert_eq!(user_initials("ani wijaya"), "AW");
        assert_eq!(user_initials("  Budi   Santoso   Pratama "), "BS");
        assert_eq!(user_initials("éma sári"), "ÉS");
        assert_eq!(user_initials(""), "?");
        assert_eq!(user_initials("   \t\n  "), "?");
    }
}

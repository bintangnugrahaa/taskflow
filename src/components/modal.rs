use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*};

use crate::components::{Button, ButtonVariant};

/// Combines the `DESIGN.md` modal panel recipe with a max-width utility (e.g. `"max-w-2xl"` or `"max-w-lg"`).
pub fn modal_panel_class(max_width: &str) -> String {
    let width = max_width.trim();
    if width.is_empty() {
        "w-full max-w-2xl mt-16 rounded-xl bg-white p-6 shadow-lg space-y-4".to_string()
    } else {
        format!("w-full {width} mt-16 rounded-xl bg-white p-6 shadow-lg space-y-4")
    }
}

/// Accessible dialog overlay matching `DESIGN.md` §7 and §10 (backdrop click, `✕` button, and `Esc` key).
#[component]
pub fn Modal(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] title: String,
    #[prop(into)] on_close: Callback<()>,
    #[prop(default = "max-w-2xl")] max_width: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    Effect::new(move |_| {
        if open.get() {
            let handle = window_event_listener(ev::keydown, move |ev| {
                if ev.key() == "Escape" {
                    on_close.run(());
                }
            });
            on_cleanup(move || handle.remove());
        }
    });

    let panel_class = modal_panel_class(max_width);

    view! {
        <Show when=move || open.get()>
            {
                let title_heading = title.clone();
                let title_aria = title.clone();
                let panel_class = panel_class.clone();
                let children = children.clone();
                view! {
                    <div
                        class="fixed inset-0 z-40 bg-slate-900/50 flex items-start justify-center overflow-y-auto p-4"
                        on:click=move |_| on_close.run(())
                    >
                        <div
                            role="dialog"
                            aria-modal="true"
                            aria-label=title_aria
                            class=panel_class
                            on:click=|ev| ev.stop_propagation()
                        >
                            <div class="flex items-center justify-between gap-2">
                                <h2 class="text-lg font-semibold text-slate-900">{title_heading}</h2>
                                <Button
                                    variant=ButtonVariant::Icon
                                    aria_label="Tutup"
                                    on_click=move |_| on_close.run(())
                                >
                                    "✕"
                                </Button>
                            </div>
                            {children()}
                        </div>
                    </div>
                }
            }
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::modal_panel_class;

    #[test]
    fn modal_panel_class_uses_design_tokens() {
        let default_cls = modal_panel_class("max-w-2xl");
        assert!(default_cls.contains("max-w-2xl"));
        assert!(default_cls.contains("rounded-xl"));
        assert!(default_cls.contains("p-6"));
        assert!(default_cls.contains("shadow-lg"));

        let members_cls = modal_panel_class("max-w-lg");
        assert!(members_cls.contains("max-w-lg"));
    }
}

use leptos::{ev::MouseEvent, prelude::*};

/// Visual variants matching the button recipes in `DESIGN.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Danger,
    Icon,
}

impl ButtonVariant {
    /// Returns the base Tailwind CSS class recipe for this button variant.
    pub const fn classes(self) -> &'static str {
        match self {
            Self::Primary => {
                "inline-flex items-center justify-center gap-2 rounded-md bg-primary-600 px-4 py-2 text-sm font-medium text-white hover:bg-primary-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
            }
            Self::Secondary => {
                "inline-flex items-center justify-center gap-2 rounded-md bg-white px-4 py-2 text-sm font-medium text-slate-700 border border-slate-300 hover:bg-slate-50 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
            }
            Self::Danger => {
                "inline-flex items-center justify-center gap-2 rounded-md bg-danger-600 px-4 py-2 text-sm font-medium text-white hover:bg-danger-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
            }
            Self::Icon => {
                "rounded-md p-2 text-slate-500 hover:bg-slate-100 hover:text-slate-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed"
            }
        }
    }
}

/// Combines a [`ButtonVariant`] recipe with optional layout classes (e.g. `"w-full"`).
pub fn button_class(variant: ButtonVariant, extra: &str) -> String {
    let base = variant.classes();
    let trimmed = extra.trim();
    if trimmed.is_empty() {
        base.to_string()
    } else {
        format!("{base} {trimmed}")
    }
}

/// Reusable button wrapping the `DESIGN.md` button recipes.
#[component]
pub fn Button(
    #[prop(optional)] variant: ButtonVariant,
    #[prop(default = "button")] button_type: &'static str,
    #[prop(optional, into)] class: String,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional, into)] aria_label: Option<String>,
    #[prop(optional, into)] on_click: Option<Callback<MouseEvent>>,
    children: Children,
) -> impl IntoView {
    let full_class = button_class(variant, &class);

    view! {
        <button
            type=button_type
            class=full_class
            disabled=move || disabled.get()
            aria-label=aria_label
            on:click=move |ev| {
                if let Some(cb) = on_click {
                    cb.run(ev);
                }
            }
        >
            {children()}
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::{ButtonVariant, button_class};

    #[test]
    fn button_class_combines_variant_and_extra_classes() {
        assert!(ButtonVariant::Primary.classes().contains("bg-primary-600"));
        assert!(
            ButtonVariant::Secondary
                .classes()
                .contains("border-slate-300")
        );
        assert!(ButtonVariant::Danger.classes().contains("bg-danger-600"));
        assert!(ButtonVariant::Icon.classes().contains("p-2"));

        assert_eq!(
            button_class(ButtonVariant::Primary, "  "),
            ButtonVariant::Primary.classes()
        );
        assert_eq!(
            button_class(ButtonVariant::Primary, "w-full"),
            format!("{} w-full", ButtonVariant::Primary.classes())
        );
    }
}

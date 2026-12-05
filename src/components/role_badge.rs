use leptos::prelude::*;

/// Maps a board role identifier (`"owner"`, `"member"`, `"viewer"`) to its display label and color classes.
pub fn role_badge_spec(role: &str) -> (&'static str, &'static str) {
    match role.trim() {
        "owner" => ("Owner", "bg-primary-100 text-primary-700"),
        "member" => ("Member", "bg-success-100 text-success-700"),
        _ => ("Viewer", "bg-slate-200 text-slate-600"),
    }
}

/// Builds the full `DESIGN.md` badge class string for the given role.
pub fn role_badge_class(role: &str) -> String {
    let (_, color) = role_badge_spec(role);
    format!(
        "inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium shrink-0 {color}"
    )
}

/// Displays a per-board role badge (`Owner`, `Member`, or `Viewer`).
#[component]
pub fn RoleBadge(#[prop(into)] role: String) -> impl IntoView {
    let (label, _) = role_badge_spec(&role);
    let class = role_badge_class(&role);

    view! {
        <span class=class>{label}</span>
    }
}

#[cfg(test)]
mod tests {
    use super::{role_badge_class, role_badge_spec};

    #[test]
    fn maps_roles_to_design_labels_and_colors() {
        assert_eq!(
            role_badge_spec("owner"),
            ("Owner", "bg-primary-100 text-primary-700")
        );
        assert_eq!(
            role_badge_spec("member"),
            ("Member", "bg-success-100 text-success-700")
        );
        assert_eq!(
            role_badge_spec("viewer"),
            ("Viewer", "bg-slate-200 text-slate-600")
        );
        assert_eq!(
            role_badge_spec("unknown"),
            ("Viewer", "bg-slate-200 text-slate-600")
        );

        let owner_cls = role_badge_class("owner");
        assert!(owner_cls.contains("rounded-full"));
        assert!(owner_cls.contains("bg-primary-100"));
        assert!(owner_cls.contains("text-primary-700"));
    }
}

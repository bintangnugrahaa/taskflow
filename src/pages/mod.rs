pub mod board;
pub mod boards;
pub mod login;
pub mod not_found;
pub mod register;

pub use board::BoardPage;
pub use boards::BoardsPage;
pub use login::LoginPage;
pub use not_found::NotFoundPage;
pub use register::RegisterPage;

pub(crate) fn input_class(has_error: bool) -> &'static str {
    if has_error {
        "block w-full rounded-md border border-danger-600 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-500 focus:border-primary-500 focus:ring-2 focus:ring-primary-500 focus:outline-hidden"
    } else {
        "block w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-500 focus:border-primary-500 focus:ring-2 focus:ring-primary-500 focus:outline-hidden"
    }
}

pub(crate) fn auth_input_class(has_error: bool) -> &'static str {
    input_class(has_error)
}

pub(crate) fn validate_email_field(raw: &str) -> Option<String> {
    let email = raw.trim();
    if email.is_empty() {
        return Some("Email wajib diisi".to_string());
    }
    if email.chars().count() > 254 {
        return Some("Email maksimal 254 karakter".to_string());
    }
    let valid_shape = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && !domain.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !email.chars().any(char::is_whitespace)
    });
    if !valid_shape {
        return Some("Format email tidak valid".to_string());
    }
    None
}

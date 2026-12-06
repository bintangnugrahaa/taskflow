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

pub(crate) use crate::components::{input_class, validate_email_field};

pub(crate) fn auth_input_class(has_error: bool) -> &'static str {
    input_class(has_error)
}

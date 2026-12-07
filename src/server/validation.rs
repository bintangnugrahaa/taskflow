use std::fmt;

use validator::{Validate, ValidationErrors};

use crate::server::{
    AppError,
    authz::{Role, can_grant_member_role},
    repo::users::normalize_email,
};

/// Validated input for `POST /api/auth/register`.
#[derive(Clone, PartialEq, Eq, Validate)]
pub struct RegisterInput {
    #[validate(length(min = 1, max = 50, message = "Nama harus 1–50 karakter"))]
    pub name: String,
    #[validate(
        email(message = "Format email tidak valid"),
        length(max = 254, message = "Email maksimal 254 karakter")
    )]
    pub email: String,
    #[validate(length(min = 8, max = 128, message = "Password harus 8–128 karakter"))]
    pub password: String,
}

impl fmt::Debug for RegisterInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegisterInput")
            .field("name", &self.name)
            .field("email", &self.email)
            .field("password", &"[REDACTED]")
            .finish()
    }
}

impl RegisterInput {
    /// Trims `name` and normalizes `email` (`lower(trim())`) before validation.
    pub fn new(name: String, email: String, password: String) -> Self {
        Self {
            name: name.trim().to_string(),
            email: normalize_email(&email),
            password,
        }
    }
}

/// Validated input for `POST /api/auth/login`.
#[derive(Clone, PartialEq, Eq, Validate)]
pub struct LoginInput {
    #[validate(
        email(message = "Format email tidak valid"),
        length(max = 254, message = "Email maksimal 254 karakter")
    )]
    pub email: String,
    #[validate(length(
        min = 1,
        max = 128,
        message = "Password wajib diisi (maksimal 128 karakter)"
    ))]
    pub password: String,
}

impl fmt::Debug for LoginInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginInput")
            .field("email", &self.email)
            .field("password", &"[REDACTED]")
            .finish()
    }
}

impl LoginInput {
    /// Normalizes `email` (`lower(trim())`) before validation.
    pub fn new(email: String, password: String) -> Self {
        Self {
            email: normalize_email(&email),
            password,
        }
    }
}

/// Validated input for `POST /api/boards/create` and `POST /api/boards/update`.
#[derive(Debug, Clone, PartialEq, Eq, Validate)]
pub struct BoardInput {
    #[validate(length(min = 1, max = 60, message = "Nama board harus 1–60 karakter"))]
    pub name: String,
    #[validate(length(max = 500, message = "Deskripsi board maksimal 500 karakter"))]
    pub description: Option<String>,
}

impl BoardInput {
    /// Trims `name` and normalizes blank `description` to `None` before validation.
    pub fn new(name: String, description: Option<String>) -> Self {
        Self {
            name: name.trim().to_string(),
            description: description
                .map(|d| d.trim().to_string())
                .filter(|d| !d.is_empty()),
        }
    }
}

/// Validated email input for `POST /api/members/add`.
#[derive(Debug, Clone, PartialEq, Eq, Validate)]
pub struct AddMemberInput {
    #[validate(
        email(message = "Format email tidak valid"),
        length(max = 254, message = "Email maksimal 254 karakter")
    )]
    pub email: String,
}

impl AddMemberInput {
    /// Normalizes `email` (`lower(trim())`), validates format/length, and parses the grantable role.
    pub fn parse(email: String, raw_role: &str) -> Result<(Self, Role), AppError> {
        let input = Self {
            email: normalize_email(&email),
        };
        validate_input(&input)?;
        let role = parse_grantable_member_role(raw_role)?;
        Ok((input, role))
    }
}

/// Validated list name input for `POST /api/lists/create` and `POST /api/lists/rename`.
#[derive(Debug, Clone, PartialEq, Eq, Validate)]
pub struct ListNameInput {
    #[validate(length(min = 1, max = 50, message = "Nama list harus 1–50 karakter"))]
    pub name: String,
}

impl ListNameInput {
    /// Trims `name` before validation.
    pub fn new(name: String) -> Self {
        Self {
            name: name.trim().to_string(),
        }
    }
}

/// Validated title input for `POST /api/cards/create`.
#[derive(Debug, Clone, PartialEq, Eq, Validate)]
pub struct CardTitleInput {
    #[validate(length(min = 1, max = 120, message = "Judul card harus 1–120 karakter"))]
    pub title: String,
}

impl CardTitleInput {
    /// Trims `title` before validation.
    pub fn new(title: String) -> Self {
        Self {
            title: title.trim().to_string(),
        }
    }
}

/// Validated title and description input for `POST /api/cards/update`.
#[derive(Debug, Clone, PartialEq, Eq, Validate)]
pub struct CardUpdateInput {
    #[validate(length(min = 1, max = 120, message = "Judul card harus 1–120 karakter"))]
    pub title: String,
    #[validate(length(max = 5000, message = "Deskripsi card maksimal 5000 karakter"))]
    pub description: String,
}

impl CardUpdateInput {
    /// Trims `title` and `description` before validation.
    pub fn new(title: String, description: String) -> Self {
        Self {
            title: title.trim().to_string(),
            description: description.trim().to_string(),
        }
    }
}

/// Ensures a list or card position is a finite number (rejecting `NaN` and `±Infinity`).
pub fn validate_position(position: f64) -> Result<f64, AppError> {
    if position.is_finite() {
        Ok(position)
    } else {
        Err(AppError::Validation(
            "Posisi harus berupa angka hingga".to_string(),
        ))
    }
}

/// Parses a member role permitted on board membership endpoints (`"member"` or `"viewer"`).
pub fn parse_grantable_member_role(raw: &str) -> Result<Role, AppError> {
    Role::parse(raw)
        .filter(|role| can_grant_member_role(*role))
        .ok_or_else(|| AppError::Validation("Role anggota harus member atau viewer".to_string()))
}

/// Runs `validator::Validate` and converts failures into `AppError::Validation`.
pub fn validate_input<T: Validate>(input: &T) -> Result<(), AppError> {
    input.validate().map_err(validation_errors_to_app_error)
}

fn validation_errors_to_app_error(errors: ValidationErrors) -> AppError {
    let mut field_entries: Vec<_> = errors.field_errors().into_iter().collect();
    field_entries.sort_by(|(a, _), (b, _)| a.cmp(b));

    let mut messages = Vec::new();
    for (_field, errs) in field_entries {
        for err in errs {
            let msg = err
                .message
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Input tidak valid ({})", err.code));
            if !messages.contains(&msg) {
                messages.push(msg);
            }
        }
    }

    let message = if messages.is_empty() {
        "Input tidak valid".to_string()
    } else {
        messages.join("; ")
    };

    AppError::Validation(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_input_normalizes_and_accepts_valid_boundaries() {
        let input = RegisterInput::new(
            "  Ani Wijaya  ".to_string(),
            "  Ani@Example.COM  ".to_string(),
            "12345678".to_string(),
        );
        assert_eq!(input.name, "Ani Wijaya");
        assert_eq!(input.email, "ani@example.com");
        assert_eq!(validate_input(&input), Ok(()));

        let max_name = "a".repeat(50);
        let max_password = "p".repeat(128);
        // 64 local + '@' + 189 domain = 254 chars total, valid per RFC/HTML5 limits.
        let exact_254_email = format!(
            "{}@{}.{}.{}.com",
            "u".repeat(64),
            "a".repeat(63),
            "b".repeat(63),
            "c".repeat(57)
        );
        assert_eq!(exact_254_email.chars().count(), 254);

        let max_input = RegisterInput::new(max_name, exact_254_email, max_password);
        assert_eq!(validate_input(&max_input), Ok(()));
    }

    #[test]
    fn register_input_rejects_invalid_name_email_and_password() {
        let blank_name = RegisterInput::new(
            "   ".to_string(),
            "ani@example.com".to_string(),
            "password123".to_string(),
        );
        assert!(matches!(
            validate_input(&blank_name),
            Err(AppError::Validation(_))
        ));

        let long_name = RegisterInput::new(
            "a".repeat(51),
            "ani@example.com".to_string(),
            "password123".to_string(),
        );
        assert!(matches!(
            validate_input(&long_name),
            Err(AppError::Validation(_))
        ));

        let bad_email = RegisterInput::new(
            "Ani".to_string(),
            "bukan-email".to_string(),
            "password123".to_string(),
        );
        assert!(matches!(
            validate_input(&bad_email),
            Err(AppError::Validation(_))
        ));

        let too_long_email = RegisterInput::new(
            "Ani".to_string(),
            format!(
                "{}@{}.{}.{}.com",
                "u".repeat(64),
                "a".repeat(63),
                "b".repeat(63),
                "c".repeat(58)
            ),
            "password123".to_string(),
        );
        assert_eq!(too_long_email.email.chars().count(), 255);
        assert!(matches!(
            validate_input(&too_long_email),
            Err(AppError::Validation(_))
        ));

        let short_pass = RegisterInput::new(
            "Ani".to_string(),
            "ani@example.com".to_string(),
            "1234567".to_string(),
        );
        assert!(matches!(
            validate_input(&short_pass),
            Err(AppError::Validation(_))
        ));

        let long_pass = RegisterInput::new(
            "Ani".to_string(),
            "ani@example.com".to_string(),
            "p".repeat(129),
        );
        assert!(matches!(
            validate_input(&long_pass),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn login_input_normalizes_and_validates() {
        let ok = LoginInput::new("  USER@Example.COM ".to_string(), "wrong".to_string());
        assert_eq!(ok.email, "user@example.com");
        assert_eq!(validate_input(&ok), Ok(()));

        let bad_email = LoginInput::new("invalid".to_string(), "secret123".to_string());
        assert!(matches!(
            validate_input(&bad_email),
            Err(AppError::Validation(_))
        ));

        let empty_pass = LoginInput::new("user@example.com".to_string(), String::new());
        assert!(matches!(
            validate_input(&empty_pass),
            Err(AppError::Validation(_))
        ));

        let too_long_pass = LoginInput::new("user@example.com".to_string(), "p".repeat(129));
        assert!(matches!(
            validate_input(&too_long_pass),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn debug_redacts_passwords_on_auth_inputs() {
        let reg_secret = "super-secret-register-pw";
        let reg = RegisterInput::new(
            "Ani".to_string(),
            "ani@example.com".to_string(),
            reg_secret.to_string(),
        );
        let reg_dbg = format!("{reg:?}");
        assert!(!reg_dbg.contains(reg_secret));
        assert!(reg_dbg.contains("[REDACTED]"));

        let login_secret = "super-secret-login-pw";
        let login = LoginInput::new("ani@example.com".to_string(), login_secret.to_string());
        let login_dbg = format!("{login:?}");
        assert!(!login_dbg.contains(login_secret));
        assert!(login_dbg.contains("[REDACTED]"));
    }

    #[test]
    fn board_input_normalizes_and_validates_boundaries() {
        let with_desc = BoardInput::new(
            "  Proyek TaskFlow  ".to_string(),
            Some("  Deskripsi papan  ".to_string()),
        );
        assert_eq!(with_desc.name, "Proyek TaskFlow");
        assert_eq!(with_desc.description.as_deref(), Some("Deskripsi papan"));
        assert_eq!(validate_input(&with_desc), Ok(()));

        let blank_desc = BoardInput::new("Papan".to_string(), Some("   \n\t  ".to_string()));
        assert_eq!(blank_desc.description, None);
        assert_eq!(validate_input(&blank_desc), Ok(()));

        let max_valid = BoardInput::new("b".repeat(60), Some("é".repeat(500)));
        assert_eq!(validate_input(&max_valid), Ok(()));
    }

    #[test]
    fn board_input_rejects_invalid_name_and_description() {
        for bad_name in [String::new(), "   ".to_string(), "b".repeat(61)] {
            let input = BoardInput::new(bad_name, None);
            assert!(matches!(
                validate_input(&input),
                Err(AppError::Validation(_))
            ));
        }

        let too_long_desc = BoardInput::new("Board".to_string(), Some("d".repeat(501)));
        assert!(matches!(
            validate_input(&too_long_desc),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn add_member_input_normalizes_email_and_validates_grantable_role() {
        let (input, role) = AddMemberInput::parse("  Budi@Example.COM  ".to_string(), "member")
            .expect("valid member input should succeed");
        assert_eq!(input.email, "budi@example.com");
        assert_eq!(role, Role::Member);

        let (_, viewer_role) = AddMemberInput::parse("ani@example.com".to_string(), "viewer")
            .expect("viewer role should succeed");
        assert_eq!(viewer_role, Role::Viewer);

        assert!(matches!(
            AddMemberInput::parse("bukan-email".to_string(), "member"),
            Err(AppError::Validation(_))
        ));

        for bad_role in ["owner", "", "admin", "MEMBER", " viewer"] {
            assert!(matches!(
                AddMemberInput::parse("budi@example.com".to_string(), bad_role),
                Err(AppError::Validation(_))
            ));
            assert!(matches!(
                parse_grantable_member_role(bad_role),
                Err(AppError::Validation(_))
            ));
        }
    }

    #[test]
    fn list_name_input_normalizes_and_validates_boundaries() {
        let trimmed = ListNameInput::new("  To Do  ".to_string());
        assert_eq!(trimmed.name, "To Do");
        assert_eq!(validate_input(&trimmed), Ok(()));

        let min_valid = ListNameInput::new("A".to_string());
        assert_eq!(validate_input(&min_valid), Ok(()));

        let max_valid = ListNameInput::new("é".repeat(50));
        assert_eq!(validate_input(&max_valid), Ok(()));

        for bad_name in [String::new(), "   \t\n  ".to_string(), "l".repeat(51)] {
            let input = ListNameInput::new(bad_name);
            assert!(matches!(
                validate_input(&input),
                Err(AppError::Validation(_))
            ));
        }
    }

    #[test]
    fn validate_position_accepts_finite_and_rejects_non_finite() {
        for valid in [
            0.0,
            -0.0,
            1024.0,
            -1024.0,
            1536.5,
            f64::MIN_POSITIVE,
            f64::MIN,
            f64::MAX,
        ] {
            assert_eq!(validate_position(valid), Ok(valid));
        }

        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(
                validate_position(invalid),
                Err(AppError::Validation(_))
            ));
        }
    }

    #[test]
    fn card_title_and_update_inputs_normalize_and_validate_boundaries() {
        let created = CardTitleInput::new("  Implement login  ".to_string());
        assert_eq!(created.title, "Implement login");
        assert_eq!(validate_input(&created), Ok(()));

        let min_title = CardTitleInput::new("A".to_string());
        assert_eq!(validate_input(&min_title), Ok(()));

        let max_title = CardTitleInput::new("é".repeat(120));
        assert_eq!(validate_input(&max_title), Ok(()));

        for bad_title in [String::new(), "   \t\n  ".to_string(), "c".repeat(121)] {
            let input = CardTitleInput::new(bad_title);
            assert!(matches!(
                validate_input(&input),
                Err(AppError::Validation(_))
            ));
        }

        let updated = CardUpdateInput::new("  Judul baru  ".to_string(), "   ".to_string());
        assert_eq!(updated.title, "Judul baru");
        assert_eq!(updated.description, "");
        assert_eq!(validate_input(&updated), Ok(()));

        let max_desc = CardUpdateInput::new("é".repeat(120), "é".repeat(5000));
        assert_eq!(validate_input(&max_desc), Ok(()));

        for (bad_title, bad_desc) in [
            (String::new(), "ok".to_string()),
            ("   ".to_string(), "ok".to_string()),
            ("t".repeat(121), "ok".to_string()),
            ("Judul".to_string(), "d".repeat(5001)),
        ] {
            let input = CardUpdateInput::new(bad_title, bad_desc);
            assert!(matches!(
                validate_input(&input),
                Err(AppError::Validation(_))
            ));
        }
    }
}

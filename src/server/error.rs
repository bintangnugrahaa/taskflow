use std::fmt;

/// Application error type used across server modules and repositories.
///
/// `server_fn` 0.8 already provides a blanket `From<E: std::error::Error> for ServerFnError`
/// that delegates to `Display::fmt`. Implementing `Display` manually lets `?` convert
/// `AppError` directly into `"KODE: pesan"` while redacting and logging `Internal` details.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    Unauthenticated,
    InvalidCredentials,
    Forbidden,
    NotFound,
    UserNotFound,
    Validation(String),
    Conflict(String),
    Internal(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthenticated => {
                f.write_str("UNAUTHENTICATED: Sesi tidak valid atau silakan masuk kembali")
            }
            Self::InvalidCredentials => f.write_str("UNAUTHENTICATED: Email atau password salah"),
            Self::Forbidden => f.write_str("FORBIDDEN: Anda tidak memiliki izin untuk aksi ini"),
            Self::NotFound => f.write_str("NOT_FOUND: Data tidak ditemukan"),
            Self::UserNotFound => f.write_str("NOT_FOUND: Pengguna tidak ditemukan"),
            Self::Validation(msg) => write!(f, "VALIDATION: {msg}"),
            Self::Conflict(msg) => write!(f, "CONFLICT: {msg}"),
            Self::Internal(detail) => {
                tracing::error!(error = %detail, "internal server error");
                f.write_str("INTERNAL: Terjadi kesalahan pada server")
            }
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::NotFound,
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                match db_err.constraint() {
                    Some("users_email_key") => Self::Conflict("Email sudah terdaftar".to_string()),
                    Some("board_members_pkey") => {
                        Self::Conflict("Pengguna sudah menjadi anggota board".to_string())
                    }
                    Some("board_members_one_owner") => {
                        Self::Conflict("Board hanya dapat memiliki satu owner".to_string())
                    }
                    _ => Self::Internal(err.to_string()),
                }
            }
            sqlx::Error::Database(db_err) if db_err.is_foreign_key_violation() => {
                match db_err.constraint() {
                    Some("board_members_board_id_fkey") | Some("lists_board_id_fkey") => {
                        Self::NotFound
                    }
                    Some("board_members_user_id_fkey") => Self::UserNotFound,
                    _ => Self::Internal(err.to_string()),
                }
            }
            _ => Self::Internal(err.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        borrow::Cow,
        error::Error as StdError,
        fmt, io,
        sync::{Arc, Mutex},
    };

    use leptos::prelude::ServerFnError;
    use sqlx::error::{DatabaseError, ErrorKind};

    use super::AppError;

    #[derive(Debug)]
    struct FakeDatabaseError {
        sqlstate: &'static str,
        constraint: Option<&'static str>,
        message: &'static str,
    }

    impl fmt::Display for FakeDatabaseError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.message)
        }
    }

    impl StdError for FakeDatabaseError {}

    impl DatabaseError for FakeDatabaseError {
        fn message(&self) -> &str {
            self.message
        }

        fn code(&self) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(self.sqlstate))
        }

        fn as_error(&self) -> &(dyn StdError + Send + Sync + 'static) {
            self
        }

        fn as_error_mut(&mut self) -> &mut (dyn StdError + Send + Sync + 'static) {
            self
        }

        fn into_error(self: Box<Self>) -> Box<dyn StdError + Send + Sync + 'static> {
            self
        }

        fn constraint(&self) -> Option<&str> {
            self.constraint
        }

        fn kind(&self) -> ErrorKind {
            match self.sqlstate {
                "23505" => ErrorKind::UniqueViolation,
                "23503" => ErrorKind::ForeignKeyViolation,
                _ => ErrorKind::Other,
            }
        }
    }

    #[derive(Clone, Default)]
    struct SharedLogBuffer(Arc<Mutex<Vec<u8>>>);

    impl SharedLogBuffer {
        fn contents(&self) -> String {
            let guard = self.0.lock().expect("log buffer mutex poisoned");
            String::from_utf8_lossy(&guard).into_owned()
        }
    }

    struct BufferWriter(Arc<Mutex<Vec<u8>>>);

    impl io::Write for BufferWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut guard = self.0.lock().expect("log buffer mutex poisoned");
            guard.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SharedLogBuffer {
        type Writer = BufferWriter;

        fn make_writer(&'a self) -> Self::Writer {
            BufferWriter(Arc::clone(&self.0))
        }
    }

    fn convert_via_question_mark(res: Result<(), AppError>) -> Result<(), ServerFnError> {
        res?;
        Ok(())
    }

    #[test]
    fn converts_all_variants_to_server_fn_error_with_code_prefix() {
        let cases = [
            (
                AppError::Unauthenticated,
                "UNAUTHENTICATED: Sesi tidak valid atau silakan masuk kembali",
            ),
            (
                AppError::InvalidCredentials,
                "UNAUTHENTICATED: Email atau password salah",
            ),
            (
                AppError::Forbidden,
                "FORBIDDEN: Anda tidak memiliki izin untuk aksi ini",
            ),
            (AppError::NotFound, "NOT_FOUND: Data tidak ditemukan"),
            (
                AppError::UserNotFound,
                "NOT_FOUND: Pengguna tidak ditemukan",
            ),
            (
                AppError::Validation("Judul card wajib diisi".to_string()),
                "VALIDATION: Judul card wajib diisi",
            ),
            (
                AppError::Conflict("Email sudah terdaftar".to_string()),
                "CONFLICT: Email sudah terdaftar",
            ),
        ];

        for (app_err, expected_msg) in cases {
            let converted: ServerFnError = ServerFnError::from(app_err);
            assert_eq!(
                converted,
                ServerFnError::ServerError(expected_msg.to_string())
            );
        }

        let via_q = convert_via_question_mark(Err(AppError::Validation("Input salah".to_string())))
            .expect_err("expected error conversion via ?");
        assert_eq!(
            via_q,
            ServerFnError::ServerError("VALIDATION: Input salah".to_string())
        );
    }

    #[test]
    fn internal_error_hides_detail_and_logs_with_tracing() {
        let buffer = SharedLogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(buffer.clone())
            .finish();

        let secret_detail = "postgres connection failed: password=supersecret";
        let converted = tracing::subscriber::with_default(subscriber, || {
            convert_via_question_mark(Err(AppError::Internal(secret_detail.to_string())))
                .expect_err("internal error must convert to ServerFnError")
        });

        match converted {
            ServerFnError::ServerError(msg) => {
                assert!(msg.starts_with("INTERNAL: "), "unexpected message: {msg}");
                assert!(
                    !msg.contains("postgres") && !msg.contains("supersecret"),
                    "client message leaked internal detail: {msg}"
                );
            }
            other => panic!("expected ServerFnError::ServerError, got {other:?}"),
        }

        let logged = buffer.contents();
        assert!(
            logged.contains("ERROR"),
            "expected ERROR log, got: {logged}"
        );
        assert!(
            logged.contains(secret_detail),
            "expected original detail in log, got: {logged}"
        );
    }

    #[test]
    fn converts_sqlx_row_not_found_to_not_found() {
        let app_err = AppError::from(sqlx::Error::RowNotFound);
        assert_eq!(app_err, AppError::NotFound);
    }

    #[test]
    fn converts_relevant_sqlx_unique_violations_to_conflict() {
        let email_dup = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23505",
            constraint: Some("users_email_key"),
            message: "duplicate key value violates unique constraint \"users_email_key\"",
        }));
        assert_eq!(
            AppError::from(email_dup),
            AppError::Conflict("Email sudah terdaftar".to_string())
        );

        let member_dup = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23505",
            constraint: Some("board_members_pkey"),
            message: "duplicate key value violates unique constraint \"board_members_pkey\"",
        }));
        assert_eq!(
            AppError::from(member_dup),
            AppError::Conflict("Pengguna sudah menjadi anggota board".to_string())
        );

        let owner_dup = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23505",
            constraint: Some("board_members_one_owner"),
            message: "duplicate key value violates unique constraint \"board_members_one_owner\"",
        }));
        assert_eq!(
            AppError::from(owner_dup),
            AppError::Conflict("Board hanya dapat memiliki satu owner".to_string())
        );
    }

    #[test]
    fn converts_board_and_list_foreign_key_violations_to_not_found() {
        let missing_board_fk = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23503",
            constraint: Some("board_members_board_id_fkey"),
            message: "violates foreign key constraint \"board_members_board_id_fkey\"",
        }));
        assert_eq!(AppError::from(missing_board_fk), AppError::NotFound);

        let missing_list_board_fk = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23503",
            constraint: Some("lists_board_id_fkey"),
            message: "violates foreign key constraint \"lists_board_id_fkey\"",
        }));
        assert_eq!(AppError::from(missing_list_board_fk), AppError::NotFound);

        let missing_user_fk = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23503",
            constraint: Some("board_members_user_id_fkey"),
            message: "violates foreign key constraint \"board_members_user_id_fkey\"",
        }));
        assert_eq!(AppError::from(missing_user_fk), AppError::UserNotFound);
    }

    #[test]
    fn converts_other_sqlx_errors_to_internal() {
        let unknown_unique = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23505",
            constraint: Some("boards_pkey"),
            message: "duplicate primary key",
        }));
        assert!(matches!(
            AppError::from(unknown_unique),
            AppError::Internal(_)
        ));

        let fk_violation = sqlx::Error::Database(Box::new(FakeDatabaseError {
            sqlstate: "23503",
            constraint: Some("cards_list_board_fk"),
            message: "violates foreign key constraint",
        }));
        assert!(matches!(
            AppError::from(fk_violation),
            AppError::Internal(_)
        ));

        assert!(matches!(
            AppError::from(sqlx::Error::PoolTimedOut),
            AppError::Internal(_)
        ));
    }
}

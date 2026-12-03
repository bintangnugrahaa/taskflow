use std::fmt;

pub const DEFAULT_JWT_TTL_HOURS: u64 = 168;
pub const MIN_JWT_SECRET_LEN: usize = 32;

/// Server runtime configuration loaded from environment variables at startup.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_ttl_hours: u64,
    pub cookie_secure: bool,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[REDACTED]")
            .field("jwt_secret", &"[REDACTED]")
            .field("jwt_ttl_hours", &self.jwt_ttl_hours)
            .field("cookie_secure", &self.cookie_secure)
            .finish()
    }
}

impl Config {
    /// Loads and validates configuration from process environment variables.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|key| match std::env::var(key) {
            Ok(val) => Ok(Some(val)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(format!("{key} contains invalid UTF-8")),
        })
    }

    fn from_lookup<F>(mut lookup: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Option<String>, String>,
    {
        let database_url = match lookup("DATABASE_URL")? {
            Some(val) if !val.trim().is_empty() => val,
            Some(_) => return Err("DATABASE_URL must not be empty".to_string()),
            None => return Err("DATABASE_URL must be set".to_string()),
        };

        let jwt_secret = match lookup("JWT_SECRET")? {
            Some(val) => {
                if val.trim().is_empty() {
                    return Err("JWT_SECRET must not be blank".to_string());
                }
                let char_len = val.chars().count();
                if char_len < MIN_JWT_SECRET_LEN {
                    return Err(format!(
                        "JWT_SECRET must be at least {MIN_JWT_SECRET_LEN} characters (got {char_len})"
                    ));
                }
                val
            }
            None => return Err("JWT_SECRET must be set".to_string()),
        };

        let jwt_ttl_hours = match lookup("JWT_TTL_HOURS")? {
            Some(val) => {
                let hours = val
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| "JWT_TTL_HOURS must be a positive integer".to_string())?;
                if hours == 0
                    || hours
                        .checked_mul(3600)
                        .and_then(|secs| i64::try_from(secs).ok())
                        .is_none()
                {
                    return Err(
                        "JWT_TTL_HOURS must be a positive integer within valid duration range"
                            .to_string(),
                    );
                }
                hours
            }
            None => DEFAULT_JWT_TTL_HOURS,
        };

        let cookie_secure = match lookup("COOKIE_SECURE")? {
            Some(val) => match val.trim().to_ascii_lowercase().as_str() {
                "true" => true,
                "false" => false,
                _ => return Err("COOKIE_SECURE must be 'true' or 'false'".to_string()),
            },
            None => false,
        };

        Ok(Self {
            database_url,
            jwt_secret,
            jwt_ttl_hours,
            cookie_secure,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn load(vars: &[(&str, &str)]) -> Result<Config, String> {
        let map: HashMap<&str, &str> = vars.iter().copied().collect();
        Config::from_lookup(|key| Ok(map.get(key).map(|v| (*v).to_string())))
    }

    #[test]
    fn loads_valid_config_with_defaults() {
        let secret = "a".repeat(32);
        let cfg = load(&[
            (
                "DATABASE_URL",
                "postgres://taskflow:taskflow@localhost:5432/taskflow",
            ),
            ("JWT_SECRET", &secret),
        ])
        .expect("valid config should succeed");

        assert_eq!(
            cfg.database_url,
            "postgres://taskflow:taskflow@localhost:5432/taskflow"
        );
        assert_eq!(cfg.jwt_secret, secret);
        assert_eq!(cfg.jwt_ttl_hours, 168);
        assert!(!cfg.cookie_secure);
    }

    #[test]
    fn loads_explicit_ttl_and_cookie_secure() {
        let secret = "x".repeat(40);
        let cfg = load(&[
            ("DATABASE_URL", "postgres://localhost/taskflow"),
            ("JWT_SECRET", &secret),
            ("JWT_TTL_HOURS", "24"),
            ("COOKIE_SECURE", "TRUE"),
        ])
        .expect("explicit config should succeed");

        assert_eq!(cfg.jwt_ttl_hours, 24);
        assert!(cfg.cookie_secure);
    }

    #[test]
    fn rejects_missing_or_blank_database_url() {
        let secret = "a".repeat(32);

        let err = load(&[("JWT_SECRET", &secret)]).unwrap_err();
        assert!(err.contains("DATABASE_URL"), "unexpected error: {err}");

        let err = load(&[("DATABASE_URL", "   "), ("JWT_SECRET", &secret)]).unwrap_err();
        assert!(err.contains("DATABASE_URL"), "unexpected error: {err}");
    }

    #[test]
    fn rejects_missing_jwt_secret() {
        let err = load(&[("DATABASE_URL", "postgres://localhost/taskflow")]).unwrap_err();
        assert!(err.contains("JWT_SECRET"), "unexpected error: {err}");
    }

    #[test]
    fn rejects_short_jwt_secret_without_leaking_secret() {
        let short_secret = "short-secret-with-31-chars-only";
        assert_eq!(short_secret.chars().count(), 31);

        let err = load(&[
            ("DATABASE_URL", "postgres://localhost/taskflow"),
            ("JWT_SECRET", short_secret),
        ])
        .unwrap_err();

        assert!(err.contains("JWT_SECRET"), "unexpected error: {err}");
        assert!(err.contains("32"), "unexpected error: {err}");
        assert!(
            !err.contains(short_secret),
            "error message must not leak secret: {err}"
        );
    }

    #[test]
    fn rejects_blank_jwt_secret() {
        let blank_secret = " ".repeat(32);
        let err = load(&[
            ("DATABASE_URL", "postgres://localhost/taskflow"),
            ("JWT_SECRET", &blank_secret),
        ])
        .unwrap_err();

        assert!(err.contains("JWT_SECRET"), "unexpected error: {err}");
    }

    #[test]
    fn rejects_invalid_jwt_ttl_hours() {
        let secret = "a".repeat(32);
        for bad_ttl in ["0", "-5", "abc", "", "9999999999999999"] {
            let err = load(&[
                ("DATABASE_URL", "postgres://localhost/taskflow"),
                ("JWT_SECRET", &secret),
                ("JWT_TTL_HOURS", bad_ttl),
            ])
            .unwrap_err();
            assert!(
                err.contains("JWT_TTL_HOURS"),
                "for {bad_ttl:?}, unexpected error: {err}"
            );
        }
    }

    #[test]
    fn rejects_invalid_cookie_secure() {
        let secret = "a".repeat(32);
        for bad_bool in ["yes", "1", ""] {
            let err = load(&[
                ("DATABASE_URL", "postgres://localhost/taskflow"),
                ("JWT_SECRET", &secret),
                ("COOKIE_SECURE", bad_bool),
            ])
            .unwrap_err();
            assert!(
                err.contains("COOKIE_SECURE"),
                "for {bad_bool:?}, unexpected error: {err}"
            );
        }
    }

    #[test]
    fn debug_redacts_database_url_and_jwt_secret() {
        let secret = "super-secret-jwt-value-at-least-32-chars";
        let db_url = "postgres://taskflow:supersecretpassword@localhost:5432/taskflow";
        let cfg = load(&[("DATABASE_URL", db_url), ("JWT_SECRET", secret)]).unwrap();

        let formatted = format!("{cfg:?}");
        assert!(!formatted.contains(secret));
        assert!(!formatted.contains("supersecretpassword"));
        assert!(formatted.contains("[REDACTED]"));
    }

    #[test]
    fn propagates_lookup_errors() {
        let err = Config::from_lookup(|key| {
            if key == "DATABASE_URL" {
                Err("DATABASE_URL contains invalid UTF-8".to_string())
            } else {
                Ok(None)
            }
        })
        .unwrap_err();

        assert_eq!(err, "DATABASE_URL contains invalid UTF-8");
    }
}

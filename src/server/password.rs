use argon2::{
    Argon2,
    password_hash::{self, PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

use crate::server::AppError;

/// Hashes a plaintext password using Argon2id default parameters and a random salt.
pub async fn hash_password(password: &str) -> Result<String, AppError> {
    let password = password.to_owned();

    // Offload CPU- and memory-intensive Argon2id hashing from Tokio worker threads.
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|err| AppError::Internal(format!("failed to hash password: {err}")))
    })
    .await
    .map_err(|err| AppError::Internal(format!("password hashing task failed: {err}")))?
}

/// Verifies a plaintext password against a stored PHC-formatted Argon2 hash string.
pub async fn verify_password(password: &str, hash: &str) -> Result<bool, AppError> {
    let password = password.to_owned();
    let hash = hash.to_owned();

    // Offload Argon2id verification for the same reason as hashing.
    tokio::task::spawn_blocking(move || {
        let parsed_hash = PasswordHash::new(&hash)
            .map_err(|err| AppError::Internal(format!("invalid stored password hash: {err}")))?;

        match Argon2::default().verify_password(password.as_bytes(), &parsed_hash) {
            Ok(()) => Ok(true),
            Err(password_hash::Error::PasswordInvalid) => Ok(false),
            Err(err) => Err(AppError::Internal(format!(
                "failed to verify password: {err}"
            ))),
        }
    })
    .await
    .map_err(|err| AppError::Internal(format!("password verification task failed: {err}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_and_verifies_correct_password() {
        let password = "correct-horse-battery-staple";
        let hash = hash_password(password)
            .await
            .expect("hashing password should succeed");

        assert!(
            hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "expected Argon2id v19 default params, got: {hash}"
        );
        assert!(
            verify_password(password, &hash)
                .await
                .expect("verifying matching password should succeed")
        );
    }

    #[tokio::test]
    async fn rejects_wrong_password() {
        let hash = hash_password("my-secret-password")
            .await
            .expect("hashing password should succeed");

        let matched = verify_password("wrong-password", &hash)
            .await
            .expect("verifying wrong password should return Ok(false)");

        assert!(!matched);
    }

    #[tokio::test]
    async fn produces_unique_salted_hashes_for_same_password() {
        let password = "identical-password";
        let hash_one = hash_password(password)
            .await
            .expect("first hash should succeed");
        let hash_two = hash_password(password)
            .await
            .expect("second hash should succeed");

        assert_ne!(hash_one, hash_two);
        assert!(
            verify_password(password, &hash_one)
                .await
                .expect("first hash should verify")
        );
        assert!(
            verify_password(password, &hash_two)
                .await
                .expect("second hash should verify")
        );
    }

    #[tokio::test]
    async fn returns_internal_error_for_malformed_hash() {
        let err = verify_password("any-password", "not-a-valid-phc-string")
            .await
            .expect_err("malformed PHC string must fail");

        assert!(matches!(err, AppError::Internal(_)));
    }
}

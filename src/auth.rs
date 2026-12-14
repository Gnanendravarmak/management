use crate::{error::AppError, state::AppState};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::http::{header, HeaderMap};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rand::{rngs::OsRng as RngOs, Rng};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
    pub role: String,
}
#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    email: String,
    role: String,
    exp: usize,
    iat: usize,
}
pub fn hash_secret(s: &str) -> Result<String, AppError> {
    Argon2::default()
        .hash_password(s.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|x| x.to_string())
        .map_err(|_| AppError::PasswordHash)
}
pub fn verify_secret(s: &str, h: &str) -> bool {
    PasswordHash::new(h)
        .ok()
        .map(|p| Argon2::default().verify_password(s.as_bytes(), &p).is_ok())
        .unwrap_or(false)
}
pub fn generate_otp() -> String {
    format!("{:06}", RngOs.gen_range(0..1_000_000u32))
}
pub fn issue_token(s: &AppState, id: Uuid, email: &str, role: &str) -> Result<String, AppError> {
    let now = Utc::now();
    let c = Claims {
        sub: id.to_string(),
        email: email.into(),
        role: role.into(),
        iat: now.timestamp() as usize,
        exp: (now + Duration::minutes(s.config.jwt_ttl_minutes)).timestamp() as usize,
    };
    encode(
        &Header::default(),
        &c,
        &EncodingKey::from_secret(s.config.jwt_secret.as_bytes()),
    )
    .map_err(|_| AppError::Token)
}
pub fn authenticate(h: &HeaderMap, s: &AppState) -> Result<AuthUser, AppError> {
    let raw = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let token = raw.strip_prefix("Bearer ").ok_or(AppError::Unauthorized)?;
    let c = decode::<Claims>(
        token,
        &DecodingKey::from_secret(s.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| AppError::Unauthorized)?
    .claims;
    let id = Uuid::parse_str(&c.sub).map_err(|_| AppError::Unauthorized)?;
    if c.role != "admin" && c.role != "staff" {
        return Err(AppError::Unauthorized);
    }
    Ok(AuthUser {
        id,
        email: c.email,
        role: c.role,
    })
}
pub fn require_admin(u: &AuthUser) -> Result<(), AppError> {
    if u.role == "admin" {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn otp_is_six_digits() {
        let code = generate_otp();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
    }
    #[test]
    fn only_admin_role_passes_admin_guard() {
        let admin = AuthUser {
            id: Uuid::new_v4(),
            email: "admin@example.com".into(),
            role: "admin".into(),
        };
        let staff = AuthUser {
            id: Uuid::new_v4(),
            email: "jamesbond@example.com".into(),
            role: "staff".into(),
        };
        assert!(require_admin(&admin).is_ok());
        assert!(matches!(require_admin(&staff), Err(AppError::Forbidden)));
    }
    #[test]
    fn argon2_hash_verifies_and_is_not_plaintext() {
        let hash = hash_secret("local-test-password").expect("hash");
        assert_ne!(hash, "local-test-password");
        assert!(verify_secret("local-test-password", &hash));
        assert!(!verify_secret("wrong-password", &hash));
    }
}

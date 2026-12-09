use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
};
use axum_extra::extract::{cookie::Cookie, CookieJar};
use chrono::{Duration, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::{
    models::{ApiError, UserPublic},
    AppState,
};

pub const SESSION_COOKIE_NAME: &str = "vetcare_session";

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|_| ApiError::internal("Erro ao gerar salt da senha."))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| ApiError::internal("Erro ao processar senha."))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub async fn create_session(pool: &SqlitePool, user_id: i64) -> Result<String, ApiError> {
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let now = Utc::now();
    let expires_at = now + Duration::days(7);

    sqlx::query("INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&token)
        .bind(user_id)
        .bind(now.to_rfc3339())
        .bind(expires_at.to_rfc3339())
        .execute(pool)
        .await
        .map_err(|_| ApiError::internal("Erro ao criar sessão."))?;

    Ok(token)
}

pub fn build_session_cookie(token: String) -> Cookie<'static> {
    let raw = format!(
        "{}={}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
        SESSION_COOKIE_NAME,
        token,
        7 * 24 * 60 * 60
    );
    Cookie::parse(raw).expect("valid session cookie")
}

pub fn build_logout_cookie() -> Cookie<'static> {
    let raw = format!(
        "{}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
        SESSION_COOKIE_NAME
    );
    Cookie::parse(raw).expect("valid logout cookie")
}

pub struct AuthUser(pub UserPublic);

impl<S> FromRequestParts<S> for AuthUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(SESSION_COOKIE_NAME)
            .map(|c| c.value().to_string())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| ApiError::unauthorized("Sessão não encontrada. Faça login para continuar."))?;

        let now = Utc::now().to_rfc3339();
        let user = sqlx::query_as::<_, UserPublic>(
            r#"
            SELECT u.id, u.full_name, u.email, u.phone, u.created_at
            FROM sessions s
            INNER JOIN users u ON u.id = s.user_id
            WHERE s.token = ? AND s.expires_at > ?
            "#,
        )
        .bind(&token)
        .bind(&now)
        .fetch_optional(&app_state.pool)
        .await
        .map_err(|_| ApiError::internal("Erro ao validar sessão."))?;

        match user {
            Some(u) => Ok(AuthUser(u)),
            None => Err(ApiError::unauthorized("Sessão expirada ou inválida. Faça login novamente.")),
        }
    }
}

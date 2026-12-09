use axum::{extract::State, http::StatusCode, Json};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use serde_json::{json, Value};

use crate::{
    auth::{
        build_logout_cookie, build_session_cookie, create_session, hash_password, verify_password,
        AuthUser, SESSION_COOKIE_NAME,
    },
    models::{ApiError, LoginRequest, RegisterRequest, UserPublic, UserRow},
    AppState,
};

fn is_valid_email(email: &str) -> bool {
    let parts: Vec<&str> = email.split('@').collect();
    parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.') && !parts[1].starts_with('.') && !parts[1].ends_with('.')
}

pub async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<RegisterRequest>,
) -> Result<(StatusCode, CookieJar, Json<Value>), ApiError> {
    let full_name = payload.full_name.trim();
    let email = payload.email.trim().to_lowercase();
    let phone = payload.phone.trim();
    let password = payload.password.as_str();

    if full_name.is_empty() {
        return Err(ApiError::bad_request("Nome completo é obrigatório."));
    }
    if email.is_empty() || !is_valid_email(&email) {
        return Err(ApiError::bad_request("Informe um e-mail válido."));
    }
    if phone.is_empty() || phone.chars().filter(|c| c.is_ascii_digit()).count() < 8 {
        return Err(ApiError::bad_request("Informe um telefone válido."));
    }
    if password.len() < 6 {
        return Err(ApiError::bad_request("A senha deve ter pelo menos 6 caracteres."));
    }

    let existing: Option<(i64,)> = sqlx::query_as("SELECT id FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| ApiError::internal("Erro ao verificar e-mail."))?;

    if existing.is_some() {
        return Err(ApiError::conflict("Já existe uma conta cadastrada com este e-mail."));
    }

    let password_hash = hash_password(password)?;
    let now = Utc::now().to_rfc3339();

    let result = sqlx::query(
        "INSERT INTO users (full_name, email, phone, password_hash, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(full_name)
    .bind(&email)
    .bind(phone)
    .bind(&password_hash)
    .bind(&now)
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::internal("Erro ao criar conta."))?;

    let user_id = result.last_insert_rowid();
    let token = create_session(&state.pool, user_id).await?;
    let jar = jar.add(build_session_cookie(token));

    let user = UserPublic {
        id: user_id,
        full_name: full_name.to_string(),
        email,
        phone: phone.to_string(),
        created_at: now,
    };

    Ok((StatusCode::CREATED, jar, Json(json!({ "user": user }))))
}

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<LoginRequest>,
) -> Result<(StatusCode, CookieJar, Json<Value>), ApiError> {
    let email = payload.email.trim().to_lowercase();
    let password = payload.password.as_str();

    if email.is_empty() || password.is_empty() {
        return Err(ApiError::bad_request("E-mail e senha são obrigatórios."));
    }

    let user_row = sqlx::query_as::<_, UserRow>(
        "SELECT id, full_name, email, phone, password_hash, created_at FROM users WHERE email = ?",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal("Erro ao buscar conta."))?;

    let Some(user_row) = user_row else {
        return Err(ApiError::unauthorized("E-mail ou senha inválidos."));
    };

    if !verify_password(password, &user_row.password_hash) {
        return Err(ApiError::unauthorized("E-mail ou senha inválidos."));
    }

    let token = create_session(&state.pool, user_row.id).await?;
    let jar = jar.add(build_session_cookie(token));
    let user: UserPublic = user_row.into();

    Ok((StatusCode::OK, jar, Json(json!({ "user": user }))))
}

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(StatusCode, CookieJar, Json<Value>), ApiError> {
    if let Some(cookie) = jar.get(SESSION_COOKIE_NAME) {
        let _ = sqlx::query("DELETE FROM sessions WHERE token = ?")
            .bind(cookie.value())
            .execute(&state.pool)
            .await;
    }

    let jar = jar.add(build_logout_cookie());
    Ok((StatusCode::OK, jar, Json(json!({ "ok": true }))))
}

pub async fn me(AuthUser(user): AuthUser) -> Json<Value> {
    Json(json!({ "user": user }))
}

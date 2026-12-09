use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use serde_json::{json, Value};
use tokio::fs;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    models::{ApiError, Pet},
    AppState,
};

const MAX_PHOTO_BYTES: usize = 5 * 1024 * 1024; // 5 MB

pub async fn list_pets(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<Value>, ApiError> {
    let pets = sqlx::query_as::<_, Pet>(
        r#"
        SELECT id, user_id, species, name, size, weight_kg, photo_url, created_at
        FROM pets
        WHERE user_id = ?
        ORDER BY id DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal("Erro ao carregar animais cadastrados."))?;

    Ok(Json(json!({ "pets": pets })))
}

fn detect_image_extension(content_type: Option<&str>, bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpg");
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("png");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("gif");
    }

    match content_type {
        Some("image/jpeg") | Some("image/jpg") => Some("jpg"),
        Some("image/png") => Some("png"),
        Some("image/webp") => Some("webp"),
        Some("image/gif") => Some("gif"),
        _ => None,
    }
}

pub async fn create_pet(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut species_raw: Option<String> = None;
    let mut name_raw: Option<String> = None;
    let mut size_raw: Option<String> = None;
    let mut weight_raw: Option<String> = None;
    let mut photo_data: Option<(Vec<u8>, Option<String>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::bad_request("Erro ao ler dados do formulário."))?
    {
        let field_name = field.name().unwrap_or_default().to_string();
        match field_name.as_str() {
            "species" => {
                species_raw = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::bad_request("Campo espécie inválido."))?,
                );
            }
            "name" => {
                name_raw = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::bad_request("Campo nome inválido."))?,
                );
            }
            "size" => {
                size_raw = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::bad_request("Campo tamanho inválido."))?,
                );
            }
            "weight_kg" => {
                weight_raw = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::bad_request("Campo peso inválido."))?,
                );
            }
            "photo" => {
                let content_type = field.content_type().map(|ct| ct.to_string());
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| ApiError::bad_request("Erro ao ler foto enviada."))?;
                if !bytes.is_empty() {
                    if bytes.len() > MAX_PHOTO_BYTES {
                        return Err(ApiError::payload_too_large(
                            "A foto deve ter no máximo 5 MB.",
                        ));
                    }
                    photo_data = Some((bytes.to_vec(), content_type));
                }
            }
            _ => {}
        }
    }

    let species = match species_raw
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_lowercase()
        .as_str()
    {
        "cat" | "gato" => "cat",
        "dog" | "cachorro" => "dog",
        _ => {
            return Err(ApiError::bad_request(
                "Escolha a espécie do animal (gato ou cachorro).",
            ));
        }
    };

    let name = name_raw.unwrap_or_default().trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("O nome do animal é obrigatório."));
    }

    let size = match size_raw
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_lowercase()
        .as_str()
    {
        "pequeno" => "pequeno",
        "medio" | "médio" => "medio",
        "grande" => "grande",
        _ => {
            return Err(ApiError::bad_request(
                "Escolha o tamanho do animal (pequeno, médio ou grande).",
            ));
        }
    };

    let weight_str = weight_raw
        .unwrap_or_default()
        .trim()
        .replace(',', ".");
    let weight_kg: f64 = weight_str
        .parse()
        .map_err(|_| ApiError::bad_request("Informe um peso válido em quilos."))?;

    if !weight_kg.is_finite() || weight_kg <= 0.0 || weight_kg > 300.0 {
        return Err(ApiError::bad_request(
            "O peso deve ser maior que 0 kg e até 300 kg.",
        ));
    }

    let mut photo_url: Option<String> = None;
    if let Some((bytes, content_type)) = photo_data {
        let ext = detect_image_extension(content_type.as_deref(), &bytes).ok_or_else(|| {
            ApiError::bad_request("Formato de imagem inválido. Use JPG, PNG, WEBP ou GIF.")
        })?;

        fs::create_dir_all(&state.uploads_dir)
            .await
            .map_err(|_| ApiError::internal("Erro ao preparar diretório de fotos."))?;

        let filename = format!("{}.{}", Uuid::new_v4(), ext);
        let filepath = state.uploads_dir.join(&filename);
        fs::write(&filepath, &bytes)
            .await
            .map_err(|_| ApiError::internal("Erro ao salvar a foto do animal."))?;

        photo_url = Some(format!("/uploads/{}", filename));
    }

    let now = Utc::now().to_rfc3339();
    let result = sqlx::query(
        r#"
        INSERT INTO pets (user_id, species, name, size, weight_kg, photo_url, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(user.id)
    .bind(species)
    .bind(&name)
    .bind(size)
    .bind(weight_kg)
    .bind(&photo_url)
    .bind(&now)
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::internal("Erro ao salvar animal no banco de dados."))?;

    let pet = Pet {
        id: result.last_insert_rowid(),
        user_id: user.id,
        species: species.to_string(),
        name,
        size: size.to_string(),
        weight_kg,
        photo_url,
        created_at: now,
    };

    Ok((StatusCode::CREATED, Json(json!({ "pet": pet }))))
}

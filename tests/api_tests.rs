use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use vetcare_app::{build_app, db::init_pool, AppState};

async fn test_app() -> (axum::Router, std::path::PathBuf) {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let uploads_dir = std::env::temp_dir().join(format!("vetcare_test_{}", uuid::Uuid::new_v4()));
    tokio::fs::create_dir_all(&uploads_dir).await.unwrap();
    let app = build_app(AppState {
        pool,
        uploads_dir: uploads_dir.clone(),
    });
    (app, uploads_dir)
}

async fn read_json(body: Body) -> Value {
    let bytes = body.collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn full_auth_and_multiple_pets_flow() {
    let (app, uploads_dir) = test_app().await;

    // 1. Register missing required field -> 400
    let bad_reg = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "full_name": "",
                        "email": "tutor@vetcare.com",
                        "phone": "11999999999",
                        "password": "secret123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_reg.status(), StatusCode::BAD_REQUEST);

    // 2. Register valid account -> 201 + session cookie
    let reg_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "full_name": "Ana Beatriz",
                        "email": "ana@vetcare.com",
                        "phone": "(11) 98888-7777",
                        "password": "secret123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_res.status(), StatusCode::CREATED);
    let cookie = reg_res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 3. Duplicate email -> 409
    let dup_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "full_name": "Outra Ana",
                        "email": "ana@vetcare.com",
                        "phone": "11977776666",
                        "password": "secret123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::CONFLICT);

    // 4. Create first pet (cat, without photo)
    let boundary = "----VetCareBoundary";
    let body_cat = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"species\"\r\n\r\ncat\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nLuna\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"size\"\r\n\r\npequeno\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"weight_kg\"\r\n\r\n4.2\r\n\
         --{b}--\r\n",
        b = boundary
    );

    let pet1_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/pets")
                .header(header::COOKIE, &cookie)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={}", boundary),
                )
                .body(Body::from(body_cat))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pet1_res.status(), StatusCode::CREATED);
    let pet1_json = read_json(pet1_res.into_body()).await;
    assert_eq!(pet1_json["pet"]["name"], "Luna");
    assert_eq!(pet1_json["pet"]["species"], "cat");
    assert!(pet1_json["pet"]["photo_url"].is_null());

    // 5. Create second pet (dog, with PNG photo)
    let png_header: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00];
    let mut body_dog = Vec::new();
    body_dog.extend_from_slice(
        format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"species\"\r\n\r\ndog\r\n\
             --{b}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nThor\r\n\
             --{b}\r\nContent-Disposition: form-data; name=\"size\"\r\n\r\ngrande\r\n\
             --{b}\r\nContent-Disposition: form-data; name=\"weight_kg\"\r\n\r\n28.5\r\n\
             --{b}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"thor.png\"\r\nContent-Type: image/png\r\n\r\n",
            b = boundary
        )
        .as_bytes(),
    );
    body_dog.extend_from_slice(png_header);
    body_dog.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());

    let pet2_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/pets")
                .header(header::COOKIE, &cookie)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={}", boundary),
                )
                .body(Body::from(body_dog))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pet2_res.status(), StatusCode::CREATED);
    let pet2_json = read_json(pet2_res.into_body()).await;
    assert_eq!(pet2_json["pet"]["name"], "Thor");
    assert!(pet2_json["pet"]["photo_url"]
        .as_str()
        .unwrap()
        .starts_with("/uploads/"));

    // 6. List pets returns both
    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/pets")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let list_json = read_json(list_res.into_body()).await;
    assert_eq!(list_json["pets"].as_array().unwrap().len(), 2);

    // 7. Logout invalidates session
    let logout_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::OK);

    let me_after_logout = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after_logout.status(), StatusCode::UNAUTHORIZED);

    let _ = tokio::fs::remove_dir_all(&uploads_dir).await;
}

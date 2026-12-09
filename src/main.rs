use std::path::PathBuf;

use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use vetcare_app::{build_app, db::init_pool, AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vetcare_app=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://vetcare.db".to_string());
    let uploads_dir = PathBuf::from("uploads");

    tokio::fs::create_dir_all(&uploads_dir)
        .await
        .expect("Falha ao criar pasta de uploads");

    let pool = init_pool(&database_url)
        .await
        .expect("Falha ao inicializar banco de dados SQLite");

    let app = build_app(AppState { pool, uploads_dir });

    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
    let listener = TcpListener::bind(&addr)
        .await
        .expect("Falha ao iniciar servidor TCP");

    tracing::info!("VetCare rodando em http://{}", addr);
    axum::serve(listener, app)
        .await
        .expect("Erro no servidor HTTP");
}

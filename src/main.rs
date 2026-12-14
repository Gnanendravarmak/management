mod auth;
mod config;
mod email;
mod error;
mod handlers;
mod models;
mod state;
use axum::{
    http::{HeaderValue, Method},
    routing::{get, post},
    Router,
};
use config::Config;
use moka::sync::Cache;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use std::{net::SocketAddr, time::Duration};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    // tracing_subscriber::fmt()
    //     .with_env_filter(
    //         std::env::var("RUST_LOG")
    //             .unwrap_or_else(|_| "rust_task_api=info,tower_http=info".into()),
    //     )
    //     .json()
    //     .init();
    let c = Config::from_env().map_err(std::io::Error::other)?;
    let db = PgPoolOptions::new()
        .max_connections(20)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&c.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let s = AppState {
        db,
        config: c.clone(),
        email_logs: Default::default(),
        task_cache: Cache::builder()
            .time_to_live(Duration::from_secs(c.cache_ttl_seconds))
            .max_capacity(20000)
            .build(),
    };
    let app = Router::new()
        .route(
            "/health",
            get(|| async { axum::Json(serde_json::json!({"status":"ok"})) }),
        )
        .route("/seed/users", post(handlers::seed_users))
        .route("/auth/login", post(handlers::login))
        .route("/auth/verify-2fa", post(handlers::verify_2fa))
        .route("/dev/email-logs/latest", get(handlers::latest_email))
        .route("/tasks", post(handlers::create_task))
        .route("/tasks/assign", post(handlers::assign_tasks))
        .route("/tasks/view-my-tasks", get(handlers::view_my_tasks))
        .with_state(s)
        .layer(
            CorsLayer::new()
                .allow_origin("http://127.0.0.1:5173".parse::<HeaderValue>()?)
                .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                .allow_headers([
                    axum::http::header::AUTHORIZATION,
                    axum::http::header::CONTENT_TYPE,
                ]),
        )
        .layer(TraceLayer::new_for_http());
    let addr: SocketAddr = format!("{}:{}", c.host, c.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr,"API started");
    axum::serve(listener, app).await?;
    Ok(())
}

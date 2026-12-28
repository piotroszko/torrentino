use std::path::PathBuf;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{any, get},
};
use torrentino_config::{ConfigService, DEFAULT_CACHE_CAPACITY, DEFAULT_DEFINITIONS};
use torrentino_logger::{Config as LogConfig, info};
use tower_http::services::{ServeDir, ServeFile};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(serde::Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct Health {
    status: &'static str,
    app_name: String,
}

#[derive(Clone)]
struct AppState {
    config: ConfigService,
}

#[utoipa::path(
    get,
    path = "/api/v1/health",
    responses(
        (status = 200, body = Health),
        (status = 500, description = "Configuration unavailable")
    )
)]
async fn health(State(state): State<AppState>) -> Result<Json<Health>, StatusCode> {
    let app_name = state
        .config
        .get_string("app.name")
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(Health {
        status: "ok",
        app_name,
    }))
}

fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::<AppState>::new().routes(routes!(health))
}

fn openapi() -> utoipa::openapi::OpenApi {
    let (_, document) = api_router().split_for_parts();
    document
}

fn app(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let (router, document) = api_router().split_for_parts();
    let router = router
        .with_state(state)
        .route(
            "/api/openapi.json",
            get(move || {
                let document = document.clone();
                async move { Json(document) }
            }),
        )
        .route("/api", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/{*path}", any(|| async { StatusCode::NOT_FOUND }));
    match static_dir {
        Some(directory) => router.fallback_service(
            ServeDir::new(&directory)
                .append_index_html_on_directories(true)
                .fallback(ServeFile::new(directory.join("index.html"))),
        ),
        None => router,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--openapi") {
        println!("{}", serde_json::to_string(&openapi())?);
        return Ok(());
    }
    let mut log_config = LogConfig::default();
    if let Some(file) = log_config.file.as_mut() {
        "torrentino".clone_into(&mut file.prefix);
    }
    let _logger = torrentino_logger::init(log_config)?;
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://data/torrentino.db?mode=rwc".to_owned());
    if std::env::var_os("DATABASE_URL").is_none() {
        std::fs::create_dir_all("data")?;
    }
    let database = torrentino_storage::connect(&database_url).await?;
    torrentino_migration::up(&database).await?;
    let config =
        ConfigService::bootstrap(database, DEFAULT_DEFINITIONS, DEFAULT_CACHE_CAPACITY).await?;
    let address = match std::env::var("BIND_ADDR") {
        Ok(address) => address,
        Err(_) => config.get_string("server.bind_addr").await?,
    };
    let listener = tokio::net::TcpListener::bind(&address).await?;
    info!(Lifecycle, "API listening on http://{}", address);
    let static_dir = std::env::var_os("STATIC_DIR").map(PathBuf::from);
    axum::serve(listener, app(AppState { config }, static_dir)).await?;
    Ok(())
}

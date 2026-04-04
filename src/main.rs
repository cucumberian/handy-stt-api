mod api;
mod audio;
mod config;
mod middleware;
mod models;
mod state;
mod transcription;

use anyhow::Result;
use clap::Parser;
use config::Config;
use log::info;
use models::manager::ModelManager;
use state::AppState;
use transcription::engine::{EnginePool, TranscriptionEngine};

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info"),
    )
    .init();

    let config = Config::parse();
    let models_dir = config.models_dir();

    info!("Models directory: {}", models_dir.display());

    let model_manager = ModelManager::new(models_dir.clone())?;

    let selected_model = config.model.clone().unwrap_or_else(|| {
        model_manager
            .get_available_models()
            .iter()
            .find(|m| m.is_downloaded)
            .map(|m| m.id.clone())
            .unwrap_or_else(|| "parakeet-tdt-0.6b-v3".to_string())
    });

    info!("Selected model: {}", selected_model);

    let engine = if model_manager.is_model_downloaded(&selected_model) {
        let model_path = model_manager.get_model_path(&selected_model)?;
        let engine = TranscriptionEngine::new(&selected_model, &model_path, &model_manager)?;
        Some(EnginePool::new(engine))
    } else {
        info!(
            "Model {} not downloaded. Start the server and download it via POST /models/{}/download",
            selected_model, selected_model
        );
        None
    };

    let api_key = std::env::var("API_KEY").unwrap_or_else(|_| {
        let key = uuid::Uuid::new_v4().to_string();
        info!("No API_KEY set, generated: {}", key);
        key
    });

    let state = AppState {
        model_manager,
        engine,
        api_key,
    };

    let app = api::routes::create_router(state);

    let addr = format!("{}:{}", config.host, config.port);
    info!("Starting STT API on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

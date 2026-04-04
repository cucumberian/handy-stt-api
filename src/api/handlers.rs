use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    Json,
};
use crate::models::types::{ErrorResponse, HealthResponse, ModelInfo, ModelListResponse, OpenAICompletionsResponse, TranscriptionResponse};
use crate::state::AppState;
use log::info;
use std::time::Instant;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(health, list_models, download_model, transcribe, transcribe_openai),
    components(schemas(
        HealthResponse,
        ModelListResponse,
        ModelInfo,
        TranscriptionResponse,
        OpenAICompletionsResponse,
        ErrorResponse,
    )),
    tags(
        (name = "STT", description = "Speech-to-Text API"),
    ),
)]
pub struct ApiDoc;

/// Health check
#[utoipa::path(
    get,
    path = "/health",
    tag = "STT",
    responses(
        (status = 200, description = "Server health status", body = HealthResponse),
    ),
)]
pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        model_loaded: state.engine.is_some(),
        current_model: state.engine.as_ref().map(|e| e.model_id().to_string()),
    })
}

/// List available models
#[utoipa::path(
    get,
    path = "/models",
    tag = "STT",
    responses(
        (status = 200, description = "List of available models", body = ModelListResponse),
    ),
)]
pub async fn list_models(State(state): State<AppState>) -> Json<ModelListResponse> {
    let models = state.model_manager.get_available_models();
    Json(ModelListResponse { models })
}

/// Download a model
#[utoipa::path(
    post,
    path = "/models/{model_id}/download",
    tag = "STT",
    params(
        ("model_id" = String, Path, description = "Model ID (e.g. parakeet-tdt-0.6b-v3, gigaam-v3-e2e-ctc)"),
    ),
    responses(
        (status = 200, description = "Model downloaded successfully", body = serde_json::Value),
        (status = 404, description = "Model not found", body = ErrorResponse),
    ),
)]
pub async fn download_model(
    State(state): State<AppState>,
    Path(model_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorResponse>)> {
    state
        .model_manager
        .download_model(&model_id)
        .await
        .map(|msg| {
            info!("{}", msg);
            Json(serde_json::json!({ "message": msg }))
        })
        .map_err(|e| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse {
                    error: e.to_string(),
                }),
            )
        })
}

/// Transcribe audio file
#[utoipa::path(
    post,
    path = "/transcribe",
    tag = "STT",
    request_body(content = String, description = "Audio file (WAV, MP3, OGG, FLAC, AAC, M4A, OPUS)", content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Transcription result", body = TranscriptionResponse),
        (status = 400, description = "Invalid audio file or missing field", body = ErrorResponse),
        (status = 500, description = "Transcription engine error", body = ErrorResponse),
    ),
)]
pub async fn transcribe(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<TranscriptionResponse>, (StatusCode, Json<ErrorResponse>)> {
    let mut audio_bytes: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: format!("Failed to read multipart: {}", e),
            }),
        )
    })? {
        let name = field.name().unwrap_or("").to_string();
        if name == "audio" || name == "file" {
            filename = field.file_name().map(|s| s.to_string());
            audio_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| {
                        (
                            StatusCode::BAD_REQUEST,
                            Json(ErrorResponse {
                                error: format!("Failed to read audio bytes: {}", e),
                            }),
                        )
                    })?
                    .to_vec(),
            );
        }
    }

    let audio_bytes = audio_bytes.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Missing 'audio' field in multipart form".into(),
            }),
        )
    })?;

    let ext = filename
        .as_deref()
        .unwrap_or("wav")
        .rsplit('.')
        .next()
        .unwrap_or("wav");

    let temp_dir = std::env::temp_dir();
    let temp_path = temp_dir.join(format!("handy-stt-{}.{}", uuid::Uuid::new_v4(), ext));
    std::fs::write(&temp_path, &audio_bytes).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to write temp file: {}", e),
            }),
        )
    })?;

    let audio_samples = crate::audio::decoder::decode_audio_to_f32_mono(&temp_path).map_err(|e| {
        let _ = std::fs::remove_file(&temp_path);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: format!("Failed to decode audio: {}", e),
            }),
        )
    })?;

    let _ = std::fs::remove_file(&temp_path);

    if audio_samples.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Audio file contains no decodable samples".into(),
            }),
        ));
    }

    let engine = state.engine.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "No transcription engine loaded".into(),
            }),
        )
    })?;

    let start = Instant::now();
    let text = engine.transcribe(&audio_samples).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Transcription failed: {}", e),
            }),
        )
    })?;
    let duration_ms = start.elapsed().as_millis() as u64;

    info!(
        "Transcribed {} samples in {}ms",
        audio_samples.len(),
        duration_ms
    );

    Ok(Json(TranscriptionResponse {
        text,
        model: engine.model_id().to_string(),
        duration_ms,
    }))
}

/// Transcribe audio file (OpenAI-compatible endpoint for Telegram bot)
#[utoipa::path(
    post,
    path = "/audio/transcriptions",
    tag = "STT",
    request_body(content = String, description = "Audio file with form fields: file, model, response_format, language", content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Transcription result in OpenAI format", body = OpenAICompletionsResponse),
        (status = 400, description = "Invalid audio file or missing field", body = ErrorResponse),
        (status = 500, description = "Transcription engine error", body = ErrorResponse),
    ),
)]
pub async fn transcribe_openai(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<OpenAICompletionsResponse>, (StatusCode, Json<ErrorResponse>)> {
    let mut audio_bytes: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: format!("Failed to read multipart: {}", e),
            }),
        )
    })? {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            filename = field.file_name().map(|s| s.to_string());
            audio_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| {
                        (
                            StatusCode::BAD_REQUEST,
                            Json(ErrorResponse {
                                error: format!("Failed to read audio bytes: {}", e),
                            }),
                        )
                    })?
                    .to_vec(),
            );
        }
    }

    let audio_bytes = audio_bytes.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Missing 'file' field in multipart form".into(),
            }),
        )
    })?;

    let ext = filename
        .as_deref()
        .unwrap_or("wav")
        .rsplit('.')
        .next()
        .unwrap_or("wav");

    let temp_dir = std::env::temp_dir();
    let temp_path = temp_dir.join(format!("handy-stt-{}.{}", uuid::Uuid::new_v4(), ext));
    std::fs::write(&temp_path, &audio_bytes).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to write temp file: {}", e),
            }),
        )
    })?;

    let audio_samples = crate::audio::decoder::decode_audio_to_f32_mono(&temp_path).map_err(|e| {
        let _ = std::fs::remove_file(&temp_path);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: format!("Failed to decode audio: {}", e),
            }),
        )
    })?;

    let _ = std::fs::remove_file(&temp_path);

    if audio_samples.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Audio file contains no decodable samples".into(),
            }),
        ));
    }

    let engine = state.engine.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "No transcription engine loaded".into(),
            }),
        )
    })?;

    let text = engine.transcribe(&audio_samples).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Transcription failed: {}", e),
            }),
        )
    })?;

    info!("Transcribed {} samples (OpenAI endpoint)", audio_samples.len());

    Ok(Json(OpenAICompletionsResponse { text }))
}

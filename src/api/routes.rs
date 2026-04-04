use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::api::handlers::{self, ApiDoc};
use crate::middleware::require_api_key;
use crate::state::AppState;

pub fn create_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let openapi = ApiDoc::openapi();

    let protected = Router::new()
        .route("/health", get(handlers::health))
        .route("/models", get(handlers::list_models))
        .route("/models/{model_id}/download", post(handlers::download_model))
        .route("/transcribe", post(handlers::transcribe))
        .route("/audio/transcriptions", post(handlers::transcribe_openai))
        .layer(middleware::from_fn(require_api_key));

    Router::new()
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", openapi.clone()))
        .merge(protected)
        .with_state(state)
        .layer(cors)
        .layer(RequestBodyLimitLayer::new(100 * 1024 * 1024))
}

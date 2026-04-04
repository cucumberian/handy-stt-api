use crate::models::manager::ModelManager;
use crate::transcription::engine::EnginePool;

#[derive(Clone)]
pub struct AppState {
    pub model_manager: ModelManager,
    pub engine: Option<EnginePool>,
    pub api_key: String,
}

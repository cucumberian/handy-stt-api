use crate::models::manager::ModelManager;
use anyhow::Result;
use log::{debug, info};
use std::path::Path;
use std::sync::{Arc, Mutex};
use transcribe_rs::onnx::{
    gigaam::GigaAMModel,
    parakeet::{ParakeetModel, ParakeetParams, TimestampGranularity},
    Quantization,
};
use transcribe_rs::SpeechModel;

enum Engine {
    Parakeet(ParakeetModel),
    GigaAM(GigaAMModel),
}

pub struct TranscriptionEngine {
    engine: Mutex<Engine>,
    model_id: String,
}

impl TranscriptionEngine {
    pub fn new(model_id: &str, model_path: &Path, model_manager: &ModelManager) -> Result<Self> {
        let info = model_manager
            .get_model_info(model_id)
            .ok_or_else(|| anyhow::anyhow!("Unknown model: {}", model_id))?;

        let engine = match info.engine_type.as_str() {
            "parakeet" => {
                info!("Loading Parakeet model from {}", model_path.display());
                let model = ParakeetModel::load(model_path, &Quantization::Int8)?;
                Engine::Parakeet(model)
            }
            "gigaam" => {
                info!("Loading GigaAM model from {}", model_path.display());
                let model = GigaAMModel::load(model_path, &Quantization::Int8)?;
                Engine::GigaAM(model)
            }
            _ => {
                return Err(anyhow::anyhow!(
                    "Unsupported engine type: {}",
                    info.engine_type
                ))
            }
        };

        Ok(Self {
            engine: Mutex::new(engine),
            model_id: model_id.to_string(),
        })
    }

    pub fn transcribe(&self, audio: &[f32]) -> Result<String> {
        debug!("Transcribing audio: {} samples", audio.len());

        let mut guard = self.engine.lock().unwrap();
        let result = match &mut *guard {
            Engine::Parakeet(model) => {
                let params = ParakeetParams {
                    timestamp_granularity: Some(TimestampGranularity::Segment),
                    ..Default::default()
                };
                model.transcribe_with(audio, &params)?
            }
            Engine::GigaAM(model) => model.transcribe(audio, &Default::default())?,
        };

        let text = result.text.trim().to_string();
        info!("Transcription result: {}", text);
        Ok(text)
    }

    pub fn model_id(&self) -> &str {
        &self.model_id
    }
}

#[derive(Clone)]
pub struct EnginePool {
    engine: Arc<TranscriptionEngine>,
}

impl EnginePool {
    pub fn new(engine: TranscriptionEngine) -> Self {
        Self {
            engine: Arc::new(engine),
        }
    }

    pub fn transcribe(&self, audio: &[f32]) -> Result<String> {
        self.engine.transcribe(audio)
    }

    pub fn model_id(&self) -> &str {
        self.engine.model_id()
    }
}

use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(name = "handy-stt-api", about = "Speech-to-Text REST API using Handy's transcription engine")]
pub struct Config {
    #[arg(short, long, default_value = "0.0.0.0")]
    pub host: String,

    #[arg(short, long, default_value_t = 3000)]
    pub port: u16,

    #[arg(long, help = "Directory to store downloaded models")]
    pub models_dir: Option<PathBuf>,

    #[arg(long, help = "Model ID to use (e.g. small, parakeet-tdt-0.6b-v3)")]
    pub model: Option<String>,

    #[arg(long, default_value = "auto", help = "Language code (auto, en, ru, zh, etc.)")]
    pub language: String,

    #[arg(long, help = "Enable GPU acceleration for Whisper (auto, cpu, gpu)")]
    pub whisper_accelerator: Option<String>,

    #[arg(long, help = "GPU device ID for Whisper (-1 = auto)")]
    pub whisper_gpu_device: Option<i32>,
}

impl Config {
    pub fn models_dir(&self) -> PathBuf {
        self.models_dir.clone().unwrap_or_else(|| {
            dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("handy-stt-api")
                .join("models")
        })
    }
}

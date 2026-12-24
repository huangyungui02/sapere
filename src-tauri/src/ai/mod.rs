mod config;
mod embedding;
mod models;
mod providers;
mod text;
mod transcription;

pub(crate) use config::{AiConfig, ModelPreferences};
pub(crate) use embedding::{EMBEDDING_DIMENSIONS, EmbeddingModel};
#[cfg(test)]
pub(crate) use models::is_text_model;
pub(crate) use models::{
    ChatModelInfo, Provider, ThinkingLevel, embedding_models, transcription_models,
};
pub(crate) use text::TextModel;
pub(crate) use transcription::{AudioFile, AudioInput, AudioInputKind, TranscriptionProgress};

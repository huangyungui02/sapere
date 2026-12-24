mod client;
mod models;
mod transcription;

pub(crate) use client::{DEFAULT_MODEL, EMBEDDING_DIMENSIONS, GeminiClient, env_api_key};
pub(crate) use models::{
    ChatModelInfo, ThinkingLevel, is_supported_chat_model, thinking_levels_for_model,
};
pub(crate) use transcription::{TranscribedText, TranscriptionClient, WordInfo};

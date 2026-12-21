mod client;
mod models;
mod transcription;

pub(crate) use client::{
    ChatTurn, DEFAULT_MODEL, DEFAULT_THINKING_LEVEL, EMBEDDING_DIMENSIONS, GeminiClient,
    env_api_key,
};
pub(crate) use models::{
    GeminiModelInfo, ThinkingLevel, is_supported_chat_model, thinking_levels_for_model,
};
pub(crate) use transcription::{TranscribedText, WordInfo};

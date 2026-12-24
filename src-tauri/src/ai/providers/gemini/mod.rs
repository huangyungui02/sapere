mod client;
mod models;
mod transcription;

pub(in crate::ai) use client::{DEFAULT_MODEL, GeminiClient, embedding, embedding_input};
pub(in crate::ai) use models::{is_supported_chat_model, thinking_levels_for_model};
pub(in crate::ai) use transcription::{TRANSCRIPTION_MODEL, transcribe};

pub(in crate::ai) const TEXT_MODELS: &[&str] =
    &[DEFAULT_MODEL, "gemini-4-hydrogen", "gemini-4-neon"];
pub(in crate::ai) const EMBEDDING_MODEL: &str = "gemini-embedding-2";

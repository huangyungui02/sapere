mod models;
mod transcription;

pub(in crate::ai) use models::{
    DEFAULT_MODEL, EMBEDDING_MODELS, TEXT_MODELS, TRANSCRIPTION_MODEL, completion, embedding,
    model_info, thinking_params,
};
pub(in crate::ai) use transcription::transcribe;

pub(in crate::ai) const COMPATIBLE_PATH: &str = "/compatible-mode/v1";

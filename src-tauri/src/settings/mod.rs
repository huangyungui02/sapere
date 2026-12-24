pub(crate) mod commands;
mod store;

pub(crate) use store::{
    EmbeddingProgress, SettingsState, ai_config, chat_model, embedding_model, text_model,
};
#[cfg(test)]
pub(crate) use store::{get_settings, save_model_preferences};

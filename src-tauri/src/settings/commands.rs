use tauri::{State, ipc::Channel};

use crate::{
    ai::{ChatModelInfo, ModelPreferences},
    db::Database,
};

use super::store::{self, EmbeddingProgress, SettingsState, SettingsView};

#[tauri::command]
pub(crate) async fn get_settings(db: State<'_, Database>) -> Result<SettingsView, String> {
    store::get_settings(&db).await
}

#[tauri::command]
pub(crate) async fn save_provider(
    provider: String,
    api_key: Option<String>,
    base_url: Option<String>,
    db: State<'_, Database>,
    state: State<'_, SettingsState>,
) -> Result<SettingsView, String> {
    store::save_provider(&db, &state, &provider, api_key.as_deref(), base_url.as_deref()).await
}

#[tauri::command]
pub(crate) async fn verify_provider(
    provider: String,
    db: State<'_, Database>,
) -> Result<(), String> {
    store::verify_provider(&db, &provider).await
}

#[tauri::command]
pub(crate) async fn save_model_preferences(
    models: ModelPreferences,
    confirmed: bool,
    progress: Channel<EmbeddingProgress>,
    db: State<'_, Database>,
    state: State<'_, SettingsState>,
) -> Result<SettingsView, String> {
    store::save_model_preferences(&db, &state, models, confirmed, |value| {
        let _ = progress.send(value);
    })
    .await
}

#[tauri::command]
pub(crate) fn cancel_embedding_rebuild(db: State<'_, Database>) {
    store::cancel_embedding_rebuild(&db);
}

#[tauri::command]
pub(crate) async fn list_chat_models(db: State<'_, Database>) -> Result<Vec<ChatModelInfo>, String> {
    store::list_chat_models(&db).await
}

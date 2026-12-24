use tauri::{State, ipc::Channel};

use crate::db::Database;

use super::sessions::{self, Thought, ThoughtChatEvent};

#[tauri::command]
pub(crate) async fn list_thoughts(db: State<'_, Database>) -> Result<Vec<Thought>, String> {
    sessions::list_thoughts(&db).await
}

#[tauri::command]
pub(crate) async fn create_thought(
    message: String,
    db: State<'_, Database>,
) -> Result<Thought, String> {
    sessions::create_thought(&db, &message).await
}

#[tauri::command]
pub(crate) async fn rename_thought(
    thought_id: String,
    title: String,
    db: State<'_, Database>,
) -> Result<Thought, String> {
    sessions::rename_thought(&db, &thought_id, &title).await
}

#[tauri::command]
pub(crate) async fn delete_thought(
    thought_id: String,
    db: State<'_, Database>,
) -> Result<(), String> {
    sessions::delete_thought(&db, &thought_id).await
}

#[tauri::command]
pub(crate) async fn chat_thought(
    thought_id: String,
    message: String,
    model: Option<String>,
    thinking_level: Option<String>,
    stream: Channel<ThoughtChatEvent>,
    db: State<'_, Database>,
) -> Result<Thought, String> {
    sessions::chat_thought(
        &db,
        &thought_id,
        &message,
        model.as_deref(),
        thinking_level.as_deref(),
        move |update| {
            let _ = stream.send(update);
        },
    )
    .await
}

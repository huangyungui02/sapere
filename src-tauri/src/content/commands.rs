use tauri::{State, ipc::Channel};

use crate::{
    db::Database,
    points::{PointChatDelta, PointMessage},
};

use super::{chat, points, source::ContentSource, summary};

#[tauri::command]
pub(crate) async fn generate_summary(
    source: ContentSource,
    db: State<'_, Database>,
) -> Result<String, String> {
    summary::generate_summary(&db, &source).await
}

#[tauri::command]
pub(crate) async fn extract_points(
    source: ContentSource,
    db: State<'_, Database>,
) -> Result<(), String> {
    points::extract_points(&db, &source).await
}

#[tauri::command]
pub(crate) async fn add_point(
    source: ContentSource,
    content: String,
    db: State<'_, Database>,
) -> Result<(), String> {
    points::add_point(&db, &source, &content).await
}

#[tauri::command]
pub(crate) async fn get_content_chat(
    source: ContentSource,
    db: State<'_, Database>,
) -> Result<Vec<PointMessage>, String> {
    chat::content_chat_history(&db, &source).await
}

#[tauri::command]
pub(crate) async fn chat_with_content(
    source: ContentSource,
    message: String,
    model: Option<String>,
    thinking_level: Option<String>,
    stream: Channel<PointChatDelta>,
    db: State<'_, Database>,
) -> Result<Vec<PointMessage>, String> {
    chat::chat_with_content(
        &db,
        &source,
        &message,
        model.as_deref(),
        thinking_level.as_deref(),
        move |update| {
            let _ = stream.send(update);
        },
    )
    .await
}

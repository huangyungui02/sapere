use std::sync::Arc;

use tauri::{State, ipc::Channel};

use crate::db::Database;

use super::{
    chat::{self, PointChatDelta},
    merges::{self, MergedPointDeletion, PointChanges},
    store::{self, Point, PointSource, SimilarPoint},
};

#[tauri::command]
pub(crate) async fn list_points(db: State<'_, Database>) -> Result<Vec<Point>, String> {
    store::list_points(&db).await
}

#[tauri::command]
pub(crate) async fn list_similar_points(
    point_id: String,
    db: State<'_, Database>,
) -> Result<Option<Vec<SimilarPoint>>, String> {
    store::list_similar_points(&db, &point_id).await
}

#[tauri::command]
pub(crate) async fn draft_point_merge(
    point_ids: Vec<String>,
    db: State<'_, Database>,
) -> Result<String, String> {
    merges::draft_point_merge(&db, &point_ids).await
}

#[tauri::command]
pub(crate) async fn save_point_merge(
    point_ids: Vec<String>,
    content: String,
    db: State<'_, Database>,
) -> Result<Point, String> {
    merges::save_point_merge(&db, &point_ids, &content).await
}

#[tauri::command]
pub(crate) async fn delete_merged_point(
    point_id: String,
    deletion: MergedPointDeletion,
    db: State<'_, Database>,
) -> Result<PointChanges, String> {
    merges::delete_merged_point(&db, &point_id, deletion).await
}

#[tauri::command]
pub(crate) async fn update_point_status(
    point_id: String,
    status: String,
    db: State<'_, Database>,
) -> Result<Point, String> {
    store::update_point_status(&db, &point_id, &status).await
}

#[tauri::command]
pub(crate) async fn delete_point(
    point_id: String,
    db: State<'_, Database>,
) -> Result<(), String> {
    store::delete_point(&db, &point_id).await
}

#[tauri::command]
pub(crate) async fn get_point_source(
    point_id: String,
    db: State<'_, Database>,
) -> Result<PointSource, String> {
    store::get_point_source(&db, &point_id).await
}

#[tauri::command]
pub(crate) async fn chat_point(
    point_id: String,
    message: String,
    model: Option<String>,
    thinking_level: Option<String>,
    stream: Channel<PointChatDelta>,
    db: State<'_, Database>,
) -> Result<Point, String> {
    let on_delta = Arc::new(move |delta| {
        let _ = stream.send(delta);
    });
    chat::chat_point(
        &db,
        &point_id,
        &message,
        model.as_deref(),
        thinking_level.as_deref(),
        on_delta,
    )
    .await
}

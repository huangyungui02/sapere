use std::sync::Arc;

use tauri::{State, ipc::Channel};

use crate::{db::Database, points::PointRetention};

use super::{
    store::{self, PodcastEpisode, PodcastMetadata, PodcastsState},
    transcription::ExtractProgress,
};

#[tauri::command]
pub(crate) async fn list_podcasts(db: State<'_, Database>) -> Result<Vec<PodcastMetadata>, String> {
    store::list_podcasts(&db).await
}

#[tauri::command]
pub(crate) async fn import_podcast(
    url: String,
    db: State<'_, Database>,
    state: State<'_, PodcastsState>,
) -> Result<PodcastEpisode, String> {
    store::import_podcast(&db, &state, &url).await
}

#[tauri::command]
pub(crate) async fn open_podcast(
    podcast_id: String,
    db: State<'_, Database>,
) -> Result<PodcastEpisode, String> {
    store::open_podcast(&db, &podcast_id).await
}

#[tauri::command]
pub(crate) async fn open_episode(
    episode_id: String,
    db: State<'_, Database>,
) -> Result<PodcastEpisode, String> {
    store::open_episode(&db, &episode_id).await
}

#[tauri::command]
pub(crate) async fn extract_podcast(
    episode_id: String,
    progress: Channel<ExtractProgress>,
    db: State<'_, Database>,
    state: State<'_, PodcastsState>,
) -> Result<PodcastEpisode, String> {
    let report = Arc::new(move |update| {
        let _ = progress.send(update);
    });
    store::extract_podcast(&db, &state, &episode_id, report).await
}

#[tauri::command]
pub(crate) async fn delete_podcast(
    podcast_id: String,
    point_retention: PointRetention,
    db: State<'_, Database>,
    state: State<'_, PodcastsState>,
) -> Result<(), String> {
    store::delete_podcast(&db, &state, &podcast_id, point_retention).await
}

#[tauri::command]
pub(crate) async fn delete_episode(
    episode_id: String,
    point_retention: PointRetention,
    db: State<'_, Database>,
    state: State<'_, PodcastsState>,
) -> Result<(), String> {
    store::delete_episode(&db, &state, &episode_id, point_retention).await
}

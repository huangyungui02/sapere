use tauri::State;

use crate::{db::Database, points::PointRetention};

use super::{
    player::YoutubePlayer,
    store::{self, YoutubeState},
    transcript::read_transcript,
    video::YoutubeVideo,
};

#[tauri::command]
pub(crate) async fn list_youtube_videos(
    db: State<'_, Database>,
) -> Result<Vec<YoutubeVideo>, String> {
    store::list_youtube_videos(&db).await
}

#[tauri::command]
pub(crate) async fn youtube_channel_avatar(
    channel_id: String,
    db: State<'_, Database>,
) -> Result<Option<String>, String> {
    store::youtube_channel_avatar(&db, channel_id).await
}

#[tauri::command]
pub(crate) async fn import_youtube_video(
    url: String,
    db: State<'_, Database>,
    state: State<'_, YoutubeState>,
) -> Result<YoutubeVideo, String> {
    store::import_youtube_video(&db, &state, &url).await
}

#[tauri::command]
pub(crate) async fn open_youtube_video(
    video_id: String,
    db: State<'_, Database>,
) -> Result<YoutubeVideo, String> {
    store::open_youtube_video(&db, &video_id).await
}

#[tauri::command]
pub(crate) async fn delete_youtube_video(
    video_id: String,
    point_retention: PointRetention,
    db: State<'_, Database>,
    state: State<'_, YoutubeState>,
) -> Result<(), String> {
    store::delete_youtube_video(&db, &state, &video_id, point_retention).await
}

#[tauri::command]
pub(crate) async fn youtube_player_url(
    video_id: String,
    app: tauri::AppHandle,
    db: State<'_, Database>,
    player: State<'_, YoutubePlayer>,
) -> Result<String, String> {
    let video = store::open_youtube_video(&db, &video_id).await?;
    player.url(&video.video_id, &app.config().identifier).await
}

#[tauri::command]
pub(crate) async fn extract_youtube_transcript(
    video_id: String,
    app: tauri::AppHandle,
    db: State<'_, Database>,
) -> Result<YoutubeVideo, String> {
    let video = store::open_youtube_video(&db, &video_id).await?;
    if video
        .transcript
        .as_ref()
        .is_some_and(|segments| !segments.is_empty())
    {
        return Ok(video);
    }
    let transcript = read_transcript(&app, &video_id).await?;
    store::save_youtube_transcript(&db, &video_id, transcript).await
}

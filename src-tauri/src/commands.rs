use std::sync::Arc;

use tauri::{
    State,
    ipc::{Channel, InvokeBody, Request},
};

use crate::{
    database::{
        BookListItem, BookPreview, ClassificationResult, ContentChatSource, EmbeddingProgress,
        Library, MergedPointDeletion, ModelPreferences, PodcastEpisode, PodcastMetadata, Point,
        PointChanges, PointChatDelta, PointMessage, PointRetention, PointSource, SettingsView,
        SimilarPoint, Thought, ThoughtChatEvent, Topic,
    },
    epub::{analysis, chapters},
    podcast::ExtractProgress,
    providers::gemini::ChatModelInfo,
};

#[tauri::command]
pub(crate) async fn import_epub(
    request: Request<'_>,
    library: State<'_, Library>,
) -> Result<BookPreview, String> {
    let (bytes, filename) = read_epub_request(request)?;
    let model = library.text_model().await.ok();
    library
        .import(bytes, filename, |directory| async move {
            let model = model.ok_or_else(|| "offline".to_owned())?;
            analysis::plan_import(model, directory).await
        })
        .await
}

#[tauri::command]
pub(crate) async fn get_settings(library: State<'_, Library>) -> Result<SettingsView, String> {
    library.get_settings().await
}

#[tauri::command]
pub(crate) async fn save_provider(
    provider: String,
    api_key: Option<String>,
    base_url: Option<String>,
    library: State<'_, Library>,
) -> Result<SettingsView, String> {
    library
        .save_provider(&provider, api_key.as_deref(), base_url.as_deref())
        .await
}
#[tauri::command]
pub(crate) async fn verify_provider(
    provider: String,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.verify_provider(&provider).await
}
#[tauri::command]
pub(crate) async fn save_model_preferences(
    models: ModelPreferences,
    confirmed: bool,
    progress: Channel<EmbeddingProgress>,
    library: State<'_, Library>,
) -> Result<SettingsView, String> {
    library
        .save_model_preferences(models, confirmed, |value| {
            let _ = progress.send(value);
        })
        .await
}
#[tauri::command]
pub(crate) fn cancel_embedding_rebuild(library: State<'_, Library>) {
    library.cancel_embedding_rebuild();
}

#[tauri::command]
pub(crate) async fn list_books(library: State<'_, Library>) -> Result<Vec<BookListItem>, String> {
    library.list().await
}

#[tauri::command]
pub(crate) async fn open_book(
    book_id: String,
    library: State<'_, Library>,
) -> Result<BookPreview, String> {
    library.get(&book_id).await
}

#[tauri::command]
pub(crate) async fn generate_summary(
    source: ContentChatSource,
    library: State<'_, Library>,
) -> Result<String, String> {
    library.generate_summary(&source).await
}

#[tauri::command]
pub(crate) async fn extract_points(
    source: ContentChatSource,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.extract_points(&source).await
}

#[tauri::command]
pub(crate) async fn add_point(
    source: ContentChatSource,
    content: String,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.add_point(&source, &content).await
}

#[tauri::command]
pub(crate) async fn delete_book(
    book_id: String,
    point_retention: PointRetention,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.delete(&book_id, point_retention).await
}

#[tauri::command]
pub(crate) async fn list_podcasts(
    library: State<'_, Library>,
) -> Result<Vec<PodcastMetadata>, String> {
    library.list_podcasts().await
}

#[tauri::command]
pub(crate) async fn import_podcast(
    url: String,
    library: State<'_, Library>,
) -> Result<PodcastEpisode, String> {
    library.import_podcast(&url).await
}

#[tauri::command]
pub(crate) async fn open_podcast(
    podcast_id: String,
    library: State<'_, Library>,
) -> Result<PodcastEpisode, String> {
    library.open_podcast(&podcast_id).await
}

#[tauri::command]
pub(crate) async fn open_episode(
    episode_id: String,
    library: State<'_, Library>,
) -> Result<PodcastEpisode, String> {
    library.open_episode(&episode_id).await
}

#[tauri::command]
pub(crate) async fn extract_podcast(
    episode_id: String,
    progress: Channel<ExtractProgress>,
    library: State<'_, Library>,
) -> Result<PodcastEpisode, String> {
    let report = Arc::new(move |update| {
        let _ = progress.send(update);
    });
    library.extract_podcast(&episode_id, report).await
}

#[tauri::command]
pub(crate) async fn delete_podcast(
    podcast_id: String,
    point_retention: PointRetention,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.delete_podcast(&podcast_id, point_retention).await
}

#[tauri::command]
pub(crate) async fn delete_episode(
    episode_id: String,
    point_retention: PointRetention,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.delete_episode(&episode_id, point_retention).await
}

#[tauri::command]
pub(crate) async fn list_topics(library: State<'_, Library>) -> Result<Vec<Topic>, String> {
    library.list_topics().await
}

#[tauri::command]
pub(crate) async fn classify_points(
    library: State<'_, Library>,
    on_progress: Channel<String>,
) -> Result<ClassificationResult, String> {
    library
        .classify_points(|message| {
            let _ = on_progress.send(message.to_owned());
        })
        .await
}

#[tauri::command]
pub(crate) async fn list_points(library: State<'_, Library>) -> Result<Vec<Point>, String> {
    library.list_points().await
}

#[tauri::command]
pub(crate) async fn list_similar_points(
    point_id: String,
    library: State<'_, Library>,
) -> Result<Option<Vec<SimilarPoint>>, String> {
    library.list_similar_points(&point_id).await
}

#[tauri::command]
pub(crate) async fn draft_point_merge(
    point_ids: Vec<String>,
    library: State<'_, Library>,
) -> Result<String, String> {
    library.draft_point_merge(&point_ids).await
}

#[tauri::command]
pub(crate) async fn save_point_merge(
    point_ids: Vec<String>,
    content: String,
    library: State<'_, Library>,
) -> Result<Point, String> {
    library.save_point_merge(&point_ids, &content).await
}

#[tauri::command]
pub(crate) async fn delete_merged_point(
    point_id: String,
    deletion: MergedPointDeletion,
    library: State<'_, Library>,
) -> Result<PointChanges, String> {
    library.delete_merged_point(&point_id, deletion).await
}

#[tauri::command]
pub(crate) async fn update_point_status(
    point_id: String,
    status: String,
    library: State<'_, Library>,
) -> Result<Point, String> {
    library.update_point_status(&point_id, &status).await
}

#[tauri::command]
pub(crate) async fn delete_point(
    point_id: String,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.delete_point(&point_id).await
}

#[tauri::command]
pub(crate) async fn get_point_source(
    point_id: String,
    library: State<'_, Library>,
) -> Result<PointSource, String> {
    library.get_point_source(&point_id).await
}

#[tauri::command]
pub(crate) async fn list_chat_models(
    library: State<'_, Library>,
) -> Result<Vec<ChatModelInfo>, String> {
    library.list_chat_models().await
}

#[tauri::command]
pub(crate) async fn chat_point(
    point_id: String,
    message: String,
    model: Option<String>,
    thinking_level: Option<String>,
    stream: Channel<PointChatDelta>,
    library: State<'_, Library>,
) -> Result<Point, String> {
    let on_delta = Arc::new(move |delta| {
        let _ = stream.send(delta);
    });
    library
        .chat_point(
            &point_id,
            &message,
            model.as_deref(),
            thinking_level.as_deref(),
            on_delta,
        )
        .await
}

fn read_epub_request(request: Request<'_>) -> Result<(Vec<u8>, String), String> {
    let filename = request
        .headers()
        .get("x-epub-filename")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            percent_encoding::percent_decode_str(value)
                .decode_utf8()
                .ok()
        })
        .filter(|name| name.to_ascii_lowercase().ends_with(".epub"))
        .ok_or_else(|| "请选择 EPUB 文件。".to_owned())?
        .into_owned();
    let unreadable = || "无法读取传入的 EPUB 文件。".to_owned();
    let too_large = || "请选择不超过 64 MB 的 EPUB 文件。".to_owned();
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) if bytes.len() <= chapters::MAX_EPUB_BYTES => bytes.clone(),
        InvokeBody::Raw(_) => return Err(too_large()),
        InvokeBody::Json(payload) => {
            // When the webview falls back to postMessage, Tauri sends bytes as a JSON array.
            let values = payload.as_array().ok_or_else(unreadable)?;
            if values.len() > chapters::MAX_EPUB_BYTES {
                return Err(too_large());
            }
            values
                .iter()
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|byte| u8::try_from(byte).ok())
                        .ok_or_else(unreadable)
                })
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok((bytes, filename))
}

#[tauri::command]
pub(crate) async fn list_youtube_videos(
    library: State<'_, Library>,
) -> Result<Vec<crate::youtube::YoutubeVideo>, String> {
    library.list_youtube_videos().await
}

#[tauri::command]
pub(crate) async fn youtube_channel_avatar(
    channel_id: String,
    library: State<'_, Library>,
) -> Result<Option<String>, String> {
    library.youtube_channel_avatar(channel_id).await
}

#[tauri::command]
pub(crate) async fn import_youtube_video(
    url: String,
    library: State<'_, Library>,
) -> Result<crate::youtube::YoutubeVideo, String> {
    library.import_youtube_video(&url).await
}

#[tauri::command]
pub(crate) async fn open_youtube_video(
    video_id: String,
    library: State<'_, Library>,
) -> Result<crate::youtube::YoutubeVideo, String> {
    library.open_youtube_video(&video_id).await
}

#[tauri::command]
pub(crate) async fn delete_youtube_video(
    video_id: String,
    point_retention: PointRetention,
    library: State<'_, Library>,
) -> Result<(), String> {
    library
        .delete_youtube_video(&video_id, point_retention)
        .await
}

#[tauri::command]
pub(crate) async fn youtube_player_url(
    video_id: String,
    app: tauri::AppHandle,
    library: State<'_, Library>,
    player: State<'_, crate::youtube::YoutubePlayer>,
) -> Result<String, String> {
    let video = library.open_youtube_video(&video_id).await?;
    player.url(&video.video_id, &app.config().identifier).await
}

#[tauri::command]
pub(crate) async fn extract_youtube_transcript(
    video_id: String,
    app: tauri::AppHandle,
    library: State<'_, Library>,
) -> Result<crate::youtube::YoutubeVideo, String> {
    let video = library.open_youtube_video(&video_id).await?;
    if video
        .transcript
        .as_ref()
        .is_some_and(|segments| !segments.is_empty())
    {
        return Ok(video);
    }
    let transcript = crate::youtube::read_transcript(&app, &video_id).await?;
    library.save_youtube_transcript(&video_id, transcript).await
}

#[tauri::command]
pub(crate) async fn get_content_chat(
    source: ContentChatSource,
    library: State<'_, Library>,
) -> Result<Vec<PointMessage>, String> {
    library.content_chat_history(&source).await
}

#[tauri::command]
pub(crate) async fn chat_with_content(
    source: ContentChatSource,
    message: String,
    model: Option<String>,
    thinking_level: Option<String>,
    stream: Channel<PointChatDelta>,
    library: State<'_, Library>,
) -> Result<Vec<PointMessage>, String> {
    library
        .chat_with_content(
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

#[tauri::command]
pub(crate) async fn list_thoughts(library: State<'_, Library>) -> Result<Vec<Thought>, String> {
    library.list_thoughts().await
}

#[tauri::command]
pub(crate) async fn create_thought(
    message: String,
    library: State<'_, Library>,
) -> Result<Thought, String> {
    library.create_thought(&message).await
}

#[tauri::command]
pub(crate) async fn rename_thought(
    thought_id: String,
    title: String,
    library: State<'_, Library>,
) -> Result<Thought, String> {
    library.rename_thought(&thought_id, &title).await
}

#[tauri::command]
pub(crate) async fn delete_thought(
    thought_id: String,
    library: State<'_, Library>,
) -> Result<(), String> {
    library.delete_thought(&thought_id).await
}

#[tauri::command]
pub(crate) async fn chat_thought(
    thought_id: String,
    message: String,
    model: Option<String>,
    thinking_level: Option<String>,
    stream: Channel<ThoughtChatEvent>,
    library: State<'_, Library>,
) -> Result<Thought, String> {
    library
        .chat_thought(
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

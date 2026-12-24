use surrealdb::types::{RecordId, SurrealValue};
use tauri::async_runtime::Mutex;

use crate::{
    db::{Database, database_error, write_transaction},
    points::{DETACH_POINT_SOURCES, PointRetention},
    topics::{self, TOPIC_GUARD, TOPIC_WRITE},
    transcript::TranscriptSegment,
};

use super::{channel, video::{self, YoutubeVideo}};

#[derive(Default)]
pub(crate) struct YoutubeState {
    import: Mutex<()>,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChannelAvatar {
    avatar_url: Option<String>,
}

fn record(video_id: &str) -> Result<RecordId, String> {
    if !video::is_video_id(video_id) {
        return Err("无效的 YouTube 视频 ID。".into());
    }
    Ok(RecordId::new("youtube_video", video_id.to_owned()))
}

pub(crate) async fn list_youtube_videos(db: &Database) -> Result<Vec<YoutubeVideo>, String> {
    db.db
        .query(
            "SELECT <string> record::id(id) AS video_id, title, channel.name AS channel,
                    <string> record::id(channel) AS channel_id,
                    channel.avatar_url AS channel_avatar_url, description
                 FROM youtube_video ORDER BY title, video_id;",
        )
        .await
        .and_then(|mut response| response.take(0))
        .map_err(database_error)
}

pub(crate) async fn open_youtube_video(
    db: &Database,
    video_id: &str,
) -> Result<YoutubeVideo, String> {
    find_youtube_video(db, record(video_id)?)
        .await?
        .ok_or_else(|| "资料库中没有这个 YouTube 视频。".into())
}

async fn find_youtube_video(db: &Database, video: RecordId) -> Result<Option<YoutubeVideo>, String> {
    db.db
        .query(
            "SELECT <string> record::id(id) AS video_id, title, channel.name AS channel,
                    <string> record::id(channel) AS channel_id,
                    channel.avatar_url AS channel_avatar_url, description, transcript, summary
                 FROM ONLY $video;",
        )
        .bind(("video", video))
        .await
        .and_then(|mut response| response.take(0))
        .map_err(database_error)
}

pub(crate) async fn youtube_channel_avatar(
    db: &Database,
    channel_id: String,
) -> Result<Option<String>, String> {
    let record = RecordId::new("youtube_channel", channel_id.clone());
    let Some(channel) = db
        .db
        .select::<Option<ChannelAvatar>>(record.clone())
        .await
        .map_err(database_error)?
    else {
        return Ok(None);
    };
    if channel.avatar_url.is_some() {
        return Ok(channel.avatar_url);
    }
    let Some(url) = channel::fetch_channel_avatar(&channel_id).await else {
        return Ok(None);
    };
    db.db
        .query("UPDATE ONLY $channel SET avatar_url = avatar_url ?? $url RETURN VALUE avatar_url;")
        .bind(("channel", record))
        .bind(("url", url))
        .await
        .and_then(|mut response| response.take(0))
        .map_err(database_error)
}

pub(crate) async fn import_youtube_video(
    db: &Database,
    state: &YoutubeState,
    url: &str,
) -> Result<YoutubeVideo, String> {
    let video_id = video::video_id(url)?;
    let record = record(&video_id)?;
    let _import = state.import.lock().await;
    if let Some(video) = find_youtube_video(db, record.clone()).await? {
        return Ok(video);
    }
    let video = video::fetch(video_id).await?;
    save_imported_youtube(db, record.clone(), video).await?;
    find_youtube_video(db, record)
        .await?
        .ok_or_else(|| "无法保存 YouTube 视频。".into())
}

async fn save_imported_youtube(
    db: &Database,
    record: RecordId,
    video: YoutubeVideo,
) -> Result<(), String> {
    let channel = RecordId::new("youtube_channel", video.channel_id.clone());
    write_transaction(|| {
        db.db
            .query(
                "BEGIN;
                     UPSERT $channel SET name = $metadata.channel RETURN NONE;
                     CREATE $video SET title = $metadata.title,
                         description = $metadata.description,
                         channel = $channel RETURN NONE;
                     COMMIT;",
            )
            .bind(("channel", channel.clone()))
            .bind(("video", record.clone()))
            .bind(("metadata", video.clone()))
    })
    .await
}

pub(crate) async fn save_youtube_transcript(
    db: &Database,
    video_id: &str,
    transcript: Vec<TranscriptSegment>,
) -> Result<YoutubeVideo, String> {
    db.db
        .query(
            "UPDATE ONLY $video SET transcript = $transcript
                 RETURN <string> record::id(id) AS video_id, title, channel.name AS channel,
                    <string> record::id(channel) AS channel_id,
                    channel.avatar_url AS channel_avatar_url, description, transcript, summary;",
        )
        .bind(("video", record(video_id)?))
        .bind(("transcript", transcript))
        .await
        .and_then(|mut response| response.take::<Option<YoutubeVideo>>(0))
        .map_err(database_error)?
        .ok_or_else(|| "资料库中没有这个 YouTube 视频。".into())
}

pub(crate) async fn delete_youtube_video(
    db: &Database,
    state: &YoutubeState,
    video_id: &str,
    point_retention: PointRetention,
) -> Result<(), String> {
    let _vectors = db.vector_guard()?;
    let _import = state.import.lock().await;
    let _access = db.access.lock().await;
    let video = record(video_id)?;
    let mutation = topics::source_topic_deletion(
        db,
        "SELECT VALUE id FROM $source_record",
        video.clone(),
        point_retention,
    )
    .await?;
    let delete_points = point_retention.delete_statement();
    write_transaction(|| {
        db.db
            .query(format!(
                "BEGIN; {TOPIC_GUARD}
                 LET $sources = [$video];
                 {delete_points}
                 {DETACH_POINT_SOURCES}
                 DELETE $video RETURN NONE;
                 {TOPIC_WRITE} COMMIT;"
            ))
            .bind(("video", video.clone()))
            .bind(("topic_revision", mutation.revision))
            .bind(("topic_updates", mutation.updates()))
            .bind(("topic_changed", mutation.dirty))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{content, points};

    #[test]
    fn groups_imports_and_saves_video_annotations() {
        let runtime = crate::application_runtime().unwrap();
        runtime.block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let db = Database::open(directory.path(), false).await.unwrap();
            let state = YoutubeState::default();
            let id = "M7lc1UVf-VE";
            let channel_id = "UCabcdefghijklmnopqrstuv";

            assert!(
                db.db
                    .query("CREATE youtube_video:unlinked;")
                    .await
                    .unwrap()
                    .check()
                    .is_err()
            );

            for video_id in [id, "dQw4w9WgXcQ"] {
                save_imported_youtube(
                    &db,
                    record(video_id).unwrap(),
                    YoutubeVideo {
                        video_id: video_id.into(),
                        title: "示例".into(),
                        channel: "频道".into(),
                        channel_id: channel_id.into(),
                        channel_avatar_url: None,
                        description: "简介".into(),
                        transcript: None,
                        summary: None,
                    },
                )
                .await
                .unwrap();
            }
            let videos = list_youtube_videos(&db).await.unwrap();
            assert_eq!(videos.len(), 2);
            for video in videos {
                assert_eq!(video.channel_id, channel_id);
                assert_eq!(video.channel, "频道");
            }

            let url = video::watch_url(id);
            let imported = import_youtube_video(&db, &state, &url).await.unwrap();
            assert!(imported.transcript.is_none());
            assert_eq!(imported.channel_id, channel_id);

            assert!(imported.summary.is_none());
            let source = record(id).unwrap();
            assert!(
                content::save_source_summary(&db, source.clone(), "缺少文字稿")
                    .await
                    .is_err()
            );
            assert!(points::list_points(&db).await.unwrap().is_empty());
            points::append_source_points(&db, source.clone(), &["手动卡片".into()], None)
                .await
                .unwrap();
            assert!(open_youtube_video(&db, id).await.unwrap().summary.is_none());

            let saved = save_youtube_transcript(&db, id, Vec::new()).await.unwrap();
            assert_eq!(saved.transcript, Some(Vec::new()));
            let segments = vec![TranscriptSegment {
                start_secs: 61,
                text: "公开文字稿".into(),
            }];
            let updated = save_youtube_transcript(&db, id, segments.clone())
                .await
                .unwrap();
            assert_eq!(updated.channel_id, channel_id);
            let reopened = import_youtube_video(&db, &state, &url).await.unwrap();
            assert_eq!(reopened.transcript, Some(segments));
            assert!(reopened.summary.is_none());
            content::save_source_summary(&db, source.clone(), "视频摘要。")
                .await
                .unwrap();
            assert_eq!(
                open_youtube_video(&db, id)
                    .await
                    .unwrap()
                    .summary
                    .as_deref(),
                Some("视频摘要。")
            );
            assert_eq!(points::list_points(&db).await.unwrap().len(), 1);
            points::append_source_points(
                &db,
                source.clone(),
                &["手动卡片".into(), "AI 卡片".into()],
                None,
            )
            .await
            .unwrap();
            let cards = points::list_points(&db).await.unwrap();
            assert_eq!(cards.len(), 2);
            assert!(
                cards
                    .iter()
                    .all(|card| card.source_kind == "video"
                        && card.source_id == id
                        && card.source_title == "频道")
            );
            assert_eq!(cards[0].content, "手动卡片");
            assert_eq!(cards[1].content, "AI 卡片");
            let card_source = points::get_point_source(&db, &cards[0].point_id)
                .await
                .unwrap();
            assert!(
                matches!(card_source, points::PointSource::Video { transcript, .. } if transcript.len() == 1)
            );
            assert_eq!(list_youtube_videos(&db).await.unwrap().len(), 2);
            assert!(
                list_youtube_videos(&db).await.unwrap()[0]
                    .transcript
                    .is_none()
            );

            let avatar = "https://yt3.googleusercontent.com/channel-avatar";
            db.db
                .query("UPDATE $channel SET avatar_url = $avatar;")
                .bind(("channel", RecordId::new("youtube_channel", channel_id)))
                .bind(("avatar", avatar))
                .await
                .unwrap()
                .check()
                .unwrap();
            assert_eq!(
                youtube_channel_avatar(&db, channel_id.into())
                    .await
                    .unwrap()
                    .as_deref(),
                Some(avatar)
            );
            assert!(
                list_youtube_videos(&db)
                    .await
                    .unwrap()
                    .iter()
                    .all(|video| video.channel_avatar_url.as_deref() == Some(avatar))
            );
            delete_youtube_video(&db, &state, id, PointRetention::KeepAll)
                .await
                .unwrap();
            let retained = points::list_points(&db).await.unwrap();
            assert_eq!(retained.len(), 2);
            assert!(
                retained
                    .iter()
                    .all(|card| card.source_deleted
                        && card.source_kind == "video"
                        && card.source_id == id)
            );
            assert!(save_youtube_transcript(&db, id, Vec::new()).await.is_err());
            db.shutdown().await.unwrap();
        });
    }
}

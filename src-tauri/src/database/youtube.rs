use surrealdb::types::{RecordId, SurrealValue};

use crate::{
    transcript::TranscriptSegment,
    youtube::{self, YoutubeVideo},
};

use super::{
    Library, PointRetention, database_error,
    points::DETACH_POINT_SOURCES,
    topics::{TOPIC_GUARD, TOPIC_WRITE},
    write_transaction,
};

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChannelAvatar {
    avatar_url: Option<String>,
}

fn record(video_id: &str) -> Result<RecordId, String> {
    if !youtube::is_video_id(video_id) {
        return Err("无效的 YouTube 视频 ID。".into());
    }
    Ok(RecordId::new("youtube_video", video_id.to_owned()))
}

impl Library {
    pub(crate) async fn list_youtube_videos(&self) -> Result<Vec<YoutubeVideo>, String> {
        self.db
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

    pub(crate) async fn open_youtube_video(&self, video_id: &str) -> Result<YoutubeVideo, String> {
        self.find_youtube_video(record(video_id)?)
            .await?
            .ok_or_else(|| "资料库中没有这个 YouTube 视频。".into())
    }

    async fn find_youtube_video(&self, video: RecordId) -> Result<Option<YoutubeVideo>, String> {
        self.db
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
        &self,
        channel_id: String,
    ) -> Result<Option<String>, String> {
        let record = RecordId::new("youtube_channel", channel_id.clone());
        let Some(channel) = self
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
        let Some(url) = youtube::fetch_channel_avatar(&channel_id).await else {
            return Ok(None);
        };
        self.db
            .query(
                "UPDATE ONLY $channel SET avatar_url = avatar_url ?? $url RETURN VALUE avatar_url;",
            )
            .bind(("channel", record))
            .bind(("url", url))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(crate) async fn import_youtube_video(&self, url: &str) -> Result<YoutubeVideo, String> {
        let video_id = youtube::video_id(url)?;
        let record = record(&video_id)?;
        let _import = self.youtube_import.lock().await;
        if let Some(video) = self.find_youtube_video(record.clone()).await? {
            return Ok(video);
        }
        let video = youtube::fetch(video_id).await?;
        self.save_imported_youtube(record.clone(), video).await?;
        self.find_youtube_video(record)
            .await?
            .ok_or_else(|| "无法保存 YouTube 视频。".into())
    }

    async fn save_imported_youtube(
        &self,
        record: RecordId,
        video: YoutubeVideo,
    ) -> Result<(), String> {
        let channel = RecordId::new("youtube_channel", video.channel_id.clone());
        write_transaction(|| {
            self.db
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
        &self,
        video_id: &str,
        transcript: Vec<TranscriptSegment>,
    ) -> Result<YoutubeVideo, String> {
        self.db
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
        &self,
        video_id: &str,
        point_retention: PointRetention,
    ) -> Result<(), String> {
        let _vectors = self.vector_guard()?;
        let _import = self.youtube_import.lock().await;
        let _access = self.access.lock().await;
        let video = record(video_id)?;
        let mutation = self
            .source_topic_deletion(
                "SELECT VALUE id FROM $source_record",
                video.clone(),
                point_retention,
            )
            .await?;
        let delete_points = point_retention.delete_statement();
        write_transaction(|| {
            self.db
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_imports_and_saves_video_annotations() {
        let runtime = crate::application_runtime().unwrap();
        runtime.block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let library = Library::open(directory.path(), false).await.unwrap();
            let id = "M7lc1UVf-VE";
            let channel_id = "UCabcdefghijklmnopqrstuv";

            assert!(
                library
                    .db
                    .query("CREATE youtube_video:unlinked;")
                    .await
                    .unwrap()
                    .check()
                    .is_err()
            );

            for video_id in [id, "dQw4w9WgXcQ"] {
                library
                    .save_imported_youtube(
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
            let videos = library.list_youtube_videos().await.unwrap();
            assert_eq!(videos.len(), 2);
            for video in videos {
                assert_eq!(video.channel_id, channel_id);
                assert_eq!(video.channel, "频道");
            }

            let url = youtube::watch_url(id);
            let imported = library.import_youtube_video(&url).await.unwrap();
            assert!(imported.transcript.is_none());
            assert_eq!(imported.channel_id, channel_id);

            assert!(imported.summary.is_none());
            let source = record(id).unwrap();
            assert!(library.save_source_summary(source.clone(), "缺少文字稿").await.is_err());
            assert!(library.list_points().await.unwrap().is_empty());
            library.append_source_points(source.clone(), &["手动卡片".into()], None).await.unwrap();
            assert!(library.open_youtube_video(id).await.unwrap().summary.is_none());

            let saved = library
                .save_youtube_transcript(id, Vec::new())
                .await
                .unwrap();
            assert_eq!(saved.transcript, Some(Vec::new()));
            let segments = vec![TranscriptSegment {
                start_secs: 61,
                text: "公开文字稿".into(),
            }];
            let updated = library
                .save_youtube_transcript(id, segments.clone())
                .await
                .unwrap();
            assert_eq!(updated.channel_id, channel_id);
            let reopened = library.import_youtube_video(&url).await.unwrap();
            assert_eq!(reopened.transcript, Some(segments));
            assert!(reopened.summary.is_none());
            library.save_source_summary(source.clone(), "视频摘要。").await.unwrap();
            assert_eq!(library.open_youtube_video(id).await.unwrap().summary.as_deref(), Some("视频摘要。"));
            assert_eq!(library.list_points().await.unwrap().len(), 1);
            library.append_source_points(source.clone(), &["手动卡片".into(), "AI 卡片".into()], None).await.unwrap();
            let cards = library.list_points().await.unwrap();
            assert_eq!(cards.len(), 2);
            assert!(cards.iter().all(|card| card.source_kind == "video" && card.source_id == id && card.source_title == "频道"));
            assert_eq!(cards[0].content, "手动卡片");
            assert_eq!(cards[1].content, "AI 卡片");
            let card_source = library.get_point_source(&cards[0].point_id).await.unwrap();
            assert!(matches!(card_source, super::super::PointSource::Video { transcript, .. } if transcript.len() == 1));
            assert_eq!(library.list_youtube_videos().await.unwrap().len(), 2);
            assert!(
                library.list_youtube_videos().await.unwrap()[0]
                    .transcript
                    .is_none()
            );

            let avatar = "https://yt3.googleusercontent.com/channel-avatar";
            library
                .db
                .query("UPDATE $channel SET avatar_url = $avatar;")
                .bind(("channel", RecordId::new("youtube_channel", channel_id)))
                .bind(("avatar", avatar))
                .await
                .unwrap()
                .check()
                .unwrap();
            assert_eq!(
                library
                    .youtube_channel_avatar(channel_id.into())
                    .await
                    .unwrap()
                    .as_deref(),
                Some(avatar)
            );
            assert!(
                library
                    .list_youtube_videos()
                    .await
                    .unwrap()
                    .iter()
                    .all(|video| { video.channel_avatar_url.as_deref() == Some(avatar) })
            );
            library
                .delete_youtube_video(id, PointRetention::KeepAll)
                .await
                .unwrap();
            let retained = library.list_points().await.unwrap();
            assert_eq!(retained.len(), 2);
            assert!(retained.iter().all(|card| card.source_deleted && card.source_kind == "video" && card.source_id == id));
            assert!(
                library
                    .save_youtube_transcript(id, Vec::new())
                    .await
                    .is_err()
            );
            library.shutdown().await.unwrap();
        });
    }
}

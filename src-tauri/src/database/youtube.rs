use surrealdb::types::{RecordId, SurrealValue};

use crate::{
    podcast::TranscriptSegment,
    youtube::{self, YoutubeVideo},
};

use super::{Library, database_error, write_transaction};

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
                "SELECT video_id, title, channel_ref.name AS channel,
                    channel_ref.channel_id AS channel_id,
                    channel_ref.avatar_url AS channel_avatar_url, description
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
                "SELECT video_id, title, channel_ref.name AS channel,
                    channel_ref.channel_id AS channel_id,
                    channel_ref.avatar_url AS channel_avatar_url, description, transcript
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
        let channel_ref = RecordId::new("youtube_channel", video.channel_id.clone());
        write_transaction(|| {
            self.db
                .query(
                    "BEGIN;
                     UPSERT $channel_ref SET channel_id = $metadata.channel_id,
                         name = $metadata.channel RETURN NONE;
                     CREATE $video SET video_id = $metadata.video_id,
                         title = $metadata.title,
                         description = $metadata.description,
                         channel_ref = $channel_ref RETURN NONE;
                     COMMIT;",
                )
                .bind(("channel_ref", channel_ref.clone()))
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
                 RETURN video_id, title, channel_ref.name AS channel,
                    channel_ref.channel_id AS channel_id,
                    channel_ref.avatar_url AS channel_avatar_url, description, transcript;",
            )
            .bind(("video", record(video_id)?))
            .bind(("transcript", transcript))
            .await
            .and_then(|mut response| response.take::<Option<YoutubeVideo>>(0))
            .map_err(database_error)?
            .ok_or_else(|| "资料库中没有这个 YouTube 视频。".into())
    }

    pub(crate) async fn delete_youtube_video(&self, video_id: &str) -> Result<(), String> {
        let _import = self.youtube_import.lock().await;
        self.db
            .query("DELETE $video RETURN NONE;")
            .bind(("video", record(video_id)?))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_imports_and_saves_video_transcripts() {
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
            library.delete_youtube_video(id).await.unwrap();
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

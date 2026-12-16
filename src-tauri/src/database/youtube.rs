use surrealdb::types::RecordId;

use crate::{
    podcast::TranscriptSegment,
    youtube::{self, YoutubeVideo},
};

use super::{Library, database_error};

fn record(video_id: &str) -> Result<RecordId, String> {
    if !youtube::is_video_id(video_id) {
        return Err("无效的 YouTube 视频 ID。".into());
    }
    Ok(RecordId::new("youtube_video", video_id.to_owned()))
}

impl Library {
    pub(crate) async fn list_youtube_videos(&self) -> Result<Vec<YoutubeVideo>, String> {
        self.db
            .query("SELECT video_id, title, channel, description FROM youtube_video ORDER BY title, video_id;")
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(crate) async fn open_youtube_video(&self, video_id: &str) -> Result<YoutubeVideo, String> {
        self.db
            .select::<Option<YoutubeVideo>>(record(video_id)?)
            .await
            .map_err(database_error)?
            .ok_or_else(|| "资料库中没有这个 YouTube 视频。".into())
    }

    pub(crate) async fn import_youtube_video(&self, url: &str) -> Result<YoutubeVideo, String> {
        let video_id = youtube::video_id(url)?;
        let record = record(&video_id)?;
        let _import = self.youtube_import.lock().await;
        if let Some(video) = self
            .db
            .select::<Option<YoutubeVideo>>(record.clone())
            .await
            .map_err(database_error)?
        {
            return Ok(video);
        }
        let video = youtube::fetch(video_id).await?;
        self.db
            .create::<Option<YoutubeVideo>>(record)
            .content(video)
            .await
            .map_err(database_error)?
            .ok_or_else(|| "无法保存 YouTube 视频。".into())
    }

    pub(crate) async fn save_youtube_transcript(
        &self,
        video_id: &str,
        transcript: Vec<TranscriptSegment>,
    ) -> Result<YoutubeVideo, String> {
        self.db
            .query("UPDATE ONLY $video SET transcript = $transcript RETURN AFTER;")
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
            .delete::<Option<YoutubeVideo>>(record(video_id)?)
            .await
            .map_err(database_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_transcript_for_a_preexisting_video() {
        let runtime = crate::application_runtime().unwrap();
        runtime.block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let library = Library::open(directory.path(), false).await.unwrap();
            let id = "M7lc1UVf-VE";
            library
                .db
                .query("CREATE $video SET video_id = $id, title = '示例', channel = '频道', description = '';")
                .bind(("video", record(id).unwrap()))
                .bind(("id", id))
                .await
                .unwrap()
                .check()
                .unwrap();

            assert!(library.open_youtube_video(id).await.unwrap().transcript.is_none());
            let saved = library.save_youtube_transcript(id, Vec::new()).await.unwrap();
            assert_eq!(saved.transcript, Some(Vec::new()));

            let segments = vec![TranscriptSegment {
                start_secs: 61,
                text: "公开文字稿".into(),
            }];
            library.save_youtube_transcript(id, segments.clone()).await.unwrap();
            assert_eq!(library.open_youtube_video(id).await.unwrap().transcript, Some(segments));
            assert!(library.list_youtube_videos().await.unwrap()[0].transcript.is_none());
            library.delete_youtube_video(id).await.unwrap();
            assert!(library.save_youtube_transcript(id, Vec::new()).await.is_err());
            library.shutdown().await.unwrap();
        });
    }
}

use surrealdb::types::RecordId;

use crate::youtube::{self, YoutubeVideo};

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
            .query("SELECT * FROM youtube_video ORDER BY title, video_id;")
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

    pub(crate) async fn delete_youtube_video(&self, video_id: &str) -> Result<(), String> {
        let _import = self.youtube_import.lock().await;
        self.db
            .delete::<Option<YoutubeVideo>>(record(video_id)?)
            .await
            .map_err(database_error)?;
        Ok(())
    }
}

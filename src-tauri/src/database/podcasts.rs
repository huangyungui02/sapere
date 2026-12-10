use std::sync::Arc;

use serde::Serialize;
use surrealdb::types::{RecordId, SurrealValue};

use crate::podcast::{
    transcribe::{self, TranscribeContext, TranscribeProgress},
    xiaoyuzhou,
};

use super::{Library, database_error};

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct Podcast {
    pub(crate) episode_id: String,
    pub(crate) title: String,
    pub(crate) author: Option<String>,
    pub(crate) show_title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) audio_url: Option<String>,
    #[serde(skip)]
    pub(crate) audio_extension: String,
    pub(crate) transcript: Option<String>,
}

impl Library {
    pub async fn list_podcasts(&self) -> Result<Vec<Podcast>, String> {
        self.db
            .query("SELECT * FROM podcast ORDER BY title, episode_id;")
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub async fn find_podcast(&self, episode_id: &str) -> Result<Option<Podcast>, String> {
        if !xiaoyuzhou::is_episode_id(episode_id) {
            return Err("无效的小宇宙单集 ID。".into());
        }
        self.db
            .select(RecordId::new("podcast", episode_id.to_owned()))
            .await
            .map_err(database_error)
    }

    pub async fn import_podcast(&self, input: &str) -> Result<Podcast, String> {
        let url = xiaoyuzhou::episode_url(input)?;
        let episode_id = url.path().trim_start_matches("/episode/").to_owned();
        let _import = self.podcast_import.lock().await;
        let existing = self.find_podcast(&episode_id).await?;
        if let Some(podcast) = existing.as_ref()
            && podcast.audio_url.is_some()
        {
            return Ok(podcast.clone());
        }

        let client = xiaoyuzhou::podcast_client()?;
        let episode = xiaoyuzhou::fetch_episode(&client, url).await?;
        let podcast = Podcast {
            episode_id: episode_id.clone(),
            title: episode.title.clone(),
            author: episode.author.clone(),
            show_title: episode.show_title.clone(),
            description: episode.description.clone(),
            audio_url: Some(episode.audio_url().to_owned()),
            audio_extension: episode.audio_extension().to_owned(),
            transcript: existing.and_then(|item| item.transcript),
        };
        self.db
            .upsert(RecordId::new("podcast", episode_id))
            .content(podcast)
            .await
            .map_err(database_error)?
            .ok_or_else(|| "无法保存播客单集。".to_owned())
    }

    pub async fn open_podcast(&self, episode_id: &str) -> Result<Podcast, String> {
        let podcast = self
            .find_podcast(episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;
        if podcast.audio_url.is_some() {
            return Ok(podcast);
        }
        self.import_podcast(&xiaoyuzhou::source_url(episode_id)).await
    }

    pub async fn transcribe_podcast(
        &self,
        episode_id: &str,
        report: Arc<dyn Fn(TranscribeProgress) + Send + Sync>,
    ) -> Result<Podcast, String> {
        let api_key = self.resolve_gemini_api_key().await?;
        let _import = self.podcast_import.lock().await;
        let mut podcast = self
            .find_podcast(episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;

        let client = xiaoyuzhou::podcast_client()?;
        let audio_url = match podcast.audio_url.clone() {
            Some(url) => url,
            None => {
                let url = xiaoyuzhou::episode_url(&xiaoyuzhou::source_url(episode_id))?;
                let episode = xiaoyuzhou::fetch_episode(&client, url).await?;
                let fresh_url = episode.audio_url().to_owned();
                podcast.audio_url = Some(fresh_url.clone());
                podcast.audio_extension = episode.audio_extension().to_owned();
                let _: Option<Podcast> = self
                    .db
                    .upsert(RecordId::new("podcast", episode_id.to_owned()))
                    .content(podcast.clone())
                    .await
                    .map_err(database_error)?;
                fresh_url
            }
        };

        let download_report = Arc::clone(&report);
        let temp_audio = xiaoyuzhou::download_audio_to_temp(
            &client,
            &audio_url,
            &podcast.audio_extension,
            move |bytes, total| download_report(TranscribeProgress::Downloading { bytes, total }),
        )
        .await?;

        let context = TranscribeContext {
            title: podcast.title.clone(),
            author: podcast.author.clone(),
            show_title: podcast.show_title.clone(),
            description: podcast.description.clone(),
        };
        let transcript = transcribe::transcribe_audio_file(
            temp_audio,
            podcast.audio_extension.clone(),
            context,
            api_key,
            report,
        )
        .await?;

        let updated: Vec<Podcast> = self
            .db
            .query("UPDATE $record SET transcript = $transcript RETURN AFTER;")
            .bind(("record", RecordId::new("podcast", episode_id.to_owned())))
            .bind(("transcript", transcript))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        updated
            .into_iter()
            .next()
            .ok_or_else(|| "这期播客已从书库删除。".into())
    }

    pub async fn delete_podcast(&self, episode_id: &str) -> Result<(), String> {
        if !xiaoyuzhou::is_episode_id(episode_id) {
            return Err("无效的小宇宙单集 ID。".into());
        }
        let _import = self.podcast_import.lock().await;
        let _access = self.access.lock().await;
        self.db
            .query("DELETE $record RETURN NONE;")
            .bind(("record", RecordId::new("podcast", episode_id.to_owned())))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }
}

use std::sync::Arc;

use serde::Serialize;
use surrealdb::types::{RecordId, SurrealValue};

use crate::podcast::{
    EpisodeContext, ExtractProgress, TranscriptSegment,
    analysis::{self, PodcastAnalysis},
    format_transcript, transcribe, xiaoyuzhou,
};

use super::{Library, database_error, points::build_podcast_points};

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct Podcast {
    pub(crate) episode_id: String,
    pub(crate) title: String,
    pub(crate) author: Option<String>,
    pub(crate) show_title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) cover_url: Option<String>,
    pub(crate) audio_url: Option<String>,
    #[serde(skip)]
    pub(crate) audio_extension: String,
    pub(crate) transcript: Option<Vec<TranscriptSegment>>,
    pub(crate) analysis: Option<PodcastAnalysis>,
}

impl Podcast {
    fn context(&self) -> EpisodeContext {
        EpisodeContext {
            title: self.title.clone(),
            author: self.author.clone(),
            show_title: self.show_title.clone(),
            description: self.description.clone(),
        }
    }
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
            cover_url: episode.cover_url.clone(),
            audio_url: Some(episode.audio_url().to_owned()),
            audio_extension: episode.audio_extension().to_owned(),
            transcript: existing.as_ref().and_then(|item| item.transcript.clone()),
            analysis: existing.and_then(|item| item.analysis),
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

    pub async fn extract_podcast(
        &self,
        episode_id: &str,
        report: Arc<dyn Fn(ExtractProgress) + Send + Sync>,
    ) -> Result<Podcast, String> {
        let api_key = self.resolve_gemini_api_key().await?;
        let _import = self.podcast_import.lock().await;
        let mut podcast = self
            .find_podcast(episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;

        if podcast.analysis.is_some() {
            return Ok(podcast);
        }

        let context = podcast.context();

        let segments = if let Some(existing) = podcast
            .transcript
            .as_ref()
            .filter(|segments| !segments.is_empty())
        {
            existing.clone()
        } else {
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
                move |bytes, total| {
                    download_report(ExtractProgress::Downloading { bytes, total })
                },
            )
            .await?;

            let segments = transcribe::transcribe_audio_file(
                temp_audio,
                podcast.audio_extension.clone(),
                &context,
                api_key.clone(),
                Arc::clone(&report),
            )
            .await?;

            self.save_podcast_transcript(episode_id, &segments).await?;
            segments
        };

        report(ExtractProgress::Analyzing);
        let transcript = format_transcript(&segments);
        let analysis = analysis::analyze(api_key, &context, &transcript).await?;
        self.save_podcast_analysis(episode_id, analysis).await
    }

    async fn save_podcast_transcript(
        &self,
        episode_id: &str,
        segments: &[TranscriptSegment],
    ) -> Result<Podcast, String> {
        let updated: Vec<Podcast> = self
            .db
            .query("UPDATE $record SET transcript = $transcript RETURN AFTER;")
            .bind(("record", RecordId::new("podcast", episode_id.to_owned())))
            .bind(("transcript", segments.to_vec()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        updated
            .into_iter()
            .next()
            .ok_or_else(|| "这期播客已从书库删除。".into())
    }

    pub(super) async fn save_podcast_analysis(
        &self,
        episode_id: &str,
        analysis: PodcastAnalysis,
    ) -> Result<Podcast, String> {
        let _access = self.access.lock().await;
        let updated: Vec<Podcast> = self
            .db
            .query("UPDATE $record SET analysis = $analysis RETURN AFTER;")
            .bind(("record", RecordId::new("podcast", episode_id.to_owned())))
            .bind(("analysis", analysis))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        let podcast = updated
            .into_iter()
            .next()
            .ok_or_else(|| "这期播客已从书库删除。".to_owned())?;

        let point_records = podcast
            .analysis
            .as_ref()
            .map(|a| {
                build_podcast_points(
                    &podcast.episode_id,
                    &podcast.title,
                    podcast.show_title.as_deref(),
                    podcast.author.as_deref(),
                    &a.points,
                )
            })
            .unwrap_or_default();

        self.db
            .query(
                "BEGIN;
                 DELETE point WHERE source_kind = 'podcast' AND source_id = $episode_id RETURN NONE;
                 FOR $point IN $points {
                     CREATE type::record('point', $point.point_id) CONTENT $point RETURN NONE;
                 };
                 COMMIT;",
            )
            .bind(("episode_id", podcast.episode_id.clone()))
            .bind(("points", point_records))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;

        Ok(podcast)
    }

    pub async fn delete_podcast(&self, episode_id: &str) -> Result<(), String> {
        if !xiaoyuzhou::is_episode_id(episode_id) {
            return Err("无效的小宇宙单集 ID。".into());
        }
        let _import = self.podcast_import.lock().await;
        let _access = self.access.lock().await;
        self.db
            .query(
                "BEGIN;
                 DELETE point WHERE source_kind = 'podcast' AND source_id = $episode_id RETURN NONE;
                 DELETE $record RETURN NONE;
                 COMMIT;",
            )
            .bind(("episode_id", episode_id.to_owned()))
            .bind(("record", RecordId::new("podcast", episode_id.to_owned())))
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
    fn persists_podcast_transcript_and_analysis() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path(), false).await.unwrap();
                let episode_id = "66112233445566778899aabb";
                let record = RecordId::new("podcast", episode_id.to_owned());

                library
                    .db
                    .query(
                        "CREATE $record CONTENT {
                            episode_id: $episode_id,
                            title: '测试播客',
                            audio_extension: 'm4a'
                        } RETURN NONE;",
                    )
                    .bind(("record", record))
                    .bind(("episode_id", episode_id.to_owned()))
                    .await
                    .unwrap()
                    .check()
                    .unwrap();

                let initial = library.find_podcast(episode_id).await.unwrap().unwrap();
                assert!(initial.transcript.is_none());
                assert!(initial.analysis.is_none());

                let segments = vec![TranscriptSegment {
                    start_secs: 178,
                    text: "第一段转录文本。".into(),
                }];
                let after_transcript = library
                    .save_podcast_transcript(episode_id, &segments)
                    .await
                    .unwrap();
                assert_eq!(after_transcript.transcript.as_deref(), Some(segments.as_slice()));
                assert!(after_transcript.analysis.is_none());

                let expected_analysis = PodcastAnalysis {
                    points: vec!["要点一".into(), "要点二".into()],
                    summary: "播客核心摘要。".into(),
                };
                let after_analysis = library
                    .save_podcast_analysis(episode_id, expected_analysis.clone())
                    .await
                    .unwrap();
                assert_eq!(after_analysis.analysis, Some(expected_analysis.clone()));

                let reopened = library.find_podcast(episode_id).await.unwrap().unwrap();
                assert_eq!(reopened.transcript.as_deref(), Some(segments.as_slice()));
                assert_eq!(reopened.analysis, Some(expected_analysis));

                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

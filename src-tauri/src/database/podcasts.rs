use std::sync::Arc;

use serde::Serialize;
use surrealdb::types::{Datetime, RecordId, SurrealValue};

use crate::podcast::{
    EpisodeContext, ExtractProgress, TranscriptSegment,
    analysis::{self, PodcastAnalysis},
    format_transcript, transcribe, xiaoyuzhou,
};

use super::{Library, content::Content, database_error};

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct PodcastMetadata {
    pub(crate) podcast_id: String,
    pub(crate) title: String,
    pub(crate) author: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) cover_url: Option<String>,
}

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct EpisodeMetadata {
    pub(crate) episode_id: String,
    pub(crate) title: String,
    pub(crate) author: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) cover_url: Option<String>,
    published_at: Option<Datetime>,
    pub(crate) audio_url: String,
    #[serde(skip)]
    audio_extension: String,
    #[serde(skip)]
    pub(super) podcast: RecordId,
}

#[derive(Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct EpisodeListItem {
    episode_id: String,
    title: String,
    published_at: Option<Datetime>,
}

#[derive(Serialize)]
pub(crate) struct PodcastEpisode {
    #[serde(flatten)]
    metadata: EpisodeMetadata,
    show: PodcastMetadata,
    episodes: Vec<EpisodeListItem>,
    pub(crate) transcript: Option<Vec<TranscriptSegment>>,
    pub(crate) analysis: Option<PodcastAnalysis>,
}

impl Library {
    pub async fn list_podcasts(&self) -> Result<Vec<PodcastMetadata>, String> {
        self.db
            .query("SELECT * FROM podcast ORDER BY title, podcast_id;")
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(super) async fn find_podcast_metadata(
        &self,
        record: RecordId,
    ) -> Result<Option<PodcastMetadata>, String> {
        self.db.select(record).await.map_err(database_error)
    }

    pub(super) async fn find_episode_metadata(
        &self,
        episode_id: &str,
    ) -> Result<Option<EpisodeMetadata>, String> {
        if !xiaoyuzhou::is_episode_id(episode_id) {
            return Err("无效的小宇宙单集 ID。".into());
        }
        self.db
            .select(RecordId::new("episode", episode_id.to_owned()))
            .await
            .map_err(database_error)
    }

    async fn episode_content(&self, episode_id: &str) -> Result<Option<Content>, String> {
        Ok(self
            .contents(RecordId::new("episode", episode_id.to_owned()), Some(0))
            .await?
            .into_iter()
            .next())
    }

    async fn episodes(&self, podcast: RecordId) -> Result<Vec<EpisodeListItem>, String> {
        self.db
            .query(
                "SELECT episode_id, title, published_at FROM episode
                WHERE podcast = $podcast ORDER BY published_at DESC, episode_id DESC;",
            )
            .bind(("podcast", podcast))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    async fn episode_preview(&self, metadata: EpisodeMetadata) -> Result<PodcastEpisode, String> {
        let show = self
            .find_podcast_metadata(metadata.podcast.clone())
            .await?
            .ok_or("这期单集所属的节目已从书库删除。")?;
        let episodes = self.episodes(metadata.podcast.clone()).await?;
        let content = self.episode_content(&metadata.episode_id).await?;
        let (transcript, analysis) = match content {
            Some(content) => (
                content.transcript,
                content.summary.map(|summary| PodcastAnalysis {
                    points: content.points,
                    summary,
                }),
            ),
            None => (None, None),
        };
        Ok(PodcastEpisode {
            metadata,
            show,
            episodes,
            transcript,
            analysis,
        })
    }

    async fn find_episode(&self, episode_id: &str) -> Result<Option<PodcastEpisode>, String> {
        let _access = self.access.lock().await;
        match self.find_episode_metadata(episode_id).await? {
            Some(metadata) => self.episode_preview(metadata).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn import_podcast(&self, input: &str) -> Result<PodcastEpisode, String> {
        let url = xiaoyuzhou::episode_url(input)?;
        let episode_id = url.path().trim_start_matches("/episode/").to_owned();
        let _import = self.podcast_import.lock().await;
        if let Some(episode) = self.find_episode(&episode_id).await? {
            return Ok(episode);
        }

        let client = xiaoyuzhou::podcast_client()?;
        let fetched = xiaoyuzhou::fetch_episode(&client, url).await?;
        let audio_url = fetched.audio_url().to_owned();
        let audio_extension = fetched.audio_extension().to_owned();
        let show = PodcastMetadata {
            podcast_id: fetched.show.id,
            title: fetched.show.title,
            author: fetched.show.author,
            description: fetched.show.description,
            cover_url: fetched.show.cover_url,
        };
        let episode = EpisodeMetadata {
            episode_id,
            title: fetched.title,
            author: fetched.author,
            description: fetched.description,
            cover_url: fetched.cover_url,
            published_at: fetched.published_at.and_then(|date| date.parse().ok()),
            audio_url,
            audio_extension,
            podcast: RecordId::new("podcast", show.podcast_id.clone()),
        };
        let _access = self.access.lock().await;
        self.save_imported_episode(show, &episode).await?;
        self.episode_preview(episode).await
    }

    async fn save_imported_episode(
        &self,
        show: PodcastMetadata,
        episode: &EpisodeMetadata,
    ) -> Result<(), String> {
        self.db
            .query(
                "BEGIN;
                 UPSERT $podcast SET podcast_id = $show.podcast_id, title = $show.title,
                    author = $show.author ?? author, description = $show.description ?? description,
                    cover_url = $show.cover_url ?? cover_url RETURN NONE;
                 CREATE $record CONTENT $episode RETURN NONE;
                 COMMIT;",
            )
            .bind(("podcast", episode.podcast.clone()))
            .bind(("show", show))
            .bind((
                "record",
                RecordId::new("episode", episode.episode_id.clone()),
            ))
            .bind(("episode", episode.clone()))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }

    pub async fn open_podcast(&self, podcast_id: &str) -> Result<PodcastEpisode, String> {
        if !xiaoyuzhou::is_episode_id(podcast_id) {
            return Err("无效的小宇宙节目 ID。".into());
        }
        let _access = self.access.lock().await;
        let latest = self
            .episodes(RecordId::new("podcast", podcast_id.to_owned()))
            .await?
            .into_iter()
            .next()
            .ok_or("这个播客节目没有已导入的单集。")?;
        let metadata = self
            .find_episode_metadata(&latest.episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;
        self.episode_preview(metadata).await
    }

    pub async fn open_episode(&self, episode_id: &str) -> Result<PodcastEpisode, String> {
        self.find_episode(episode_id)
            .await?
            .ok_or_else(|| "书库中没有这期播客。".into())
    }

    pub async fn extract_podcast(
        &self,
        episode_id: &str,
        report: Arc<dyn Fn(ExtractProgress) + Send + Sync>,
    ) -> Result<PodcastEpisode, String> {
        let api_key = self.resolve_gemini_api_key().await?;
        let _import = self.podcast_import.lock().await;
        let podcast = self
            .find_episode(episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;

        if podcast.analysis.is_some() {
            return Ok(podcast);
        }

        let context = EpisodeContext {
            title: podcast.metadata.title.clone(),
            show_title: Some(podcast.show.title.clone()),
            author: podcast
                .metadata
                .author
                .clone()
                .or_else(|| podcast.show.author.clone()),
            description: podcast.metadata.description.clone(),
        };

        let segments = if let Some(existing) = podcast.transcript {
            existing
        } else {
            let client = xiaoyuzhou::podcast_client()?;
            let download_report = Arc::clone(&report);
            let temp_audio = xiaoyuzhou::download_audio_to_temp(
                &client,
                &podcast.metadata.audio_url,
                &podcast.metadata.audio_extension,
                move |bytes, total| download_report(ExtractProgress::Downloading { bytes, total }),
            )
            .await?;

            let segments = transcribe::transcribe_audio_file(
                temp_audio,
                podcast.metadata.audio_extension.clone(),
                &context,
                api_key.clone(),
                Arc::clone(&report),
            )
            .await?;

            self.save_podcast_transcript(&podcast.metadata, &segments)
                .await?;
            segments
        };

        report(ExtractProgress::Analyzing);
        let transcript = format_transcript(&segments);
        let analysis = analysis::analyze(api_key, &context, &transcript).await?;
        self.save_podcast_analysis(episode_id, analysis).await
    }

    pub(super) async fn save_podcast_transcript(
        &self,
        episode: &EpisodeMetadata,
        segments: &[TranscriptSegment],
    ) -> Result<(), String> {
        let _access = self.access.lock().await;
        self.db
            .query(
                "CREATE content SET source = $source, number = 0, title = $title,
                    transcript = $transcript RETURN NONE;",
            )
            .bind((
                "source",
                RecordId::new("episode", episode.episode_id.clone()),
            ))
            .bind(("title", episode.title.clone()))
            .bind(("transcript", segments.to_vec()))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }

    pub(super) async fn save_podcast_analysis(
        &self,
        episode_id: &str,
        analysis: PodcastAnalysis,
    ) -> Result<PodcastEpisode, String> {
        let content = self
            .episode_content(episode_id)
            .await?
            .ok_or("找不到这期播客的转录。")?;
        self.save_content_analysis(content.id, analysis.summary, &analysis.points)
            .await?;
        self.find_episode(episode_id)
            .await?
            .ok_or_else(|| "这期播客已从书库删除。".into())
    }

    pub async fn delete_episode(&self, episode_id: &str) -> Result<(), String> {
        let _import = self.podcast_import.lock().await;
        let _access = self.access.lock().await;
        let episode = self
            .find_episode_metadata(episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;
        self.db
            .query(
                "BEGIN;
                 LET $contents = SELECT VALUE id FROM content WHERE source = $episode;
                 DELETE point WHERE content_id IN $contents RETURN NONE;
                 DELETE content WHERE source = $episode RETURN NONE;
                 DELETE $episode RETURN NONE;
                 LET $remaining = SELECT VALUE id FROM episode WHERE podcast = $podcast LIMIT 1;
                 IF array::len($remaining) = 0 {
                    DELETE $podcast RETURN NONE;
                 };
                 COMMIT;",
            )
            .bind(("episode", RecordId::new("episode", episode.episode_id)))
            .bind(("podcast", episode.podcast))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }

    pub async fn delete_podcast(&self, podcast_id: &str) -> Result<(), String> {
        if !xiaoyuzhou::is_episode_id(podcast_id) {
            return Err("无效的小宇宙节目 ID。".into());
        }
        let _import = self.podcast_import.lock().await;
        let _access = self.access.lock().await;
        self.db
            .query(
                "BEGIN;
                 LET $episodes = SELECT VALUE id FROM episode WHERE podcast = $podcast;
                 LET $contents = SELECT VALUE id FROM content WHERE source IN $episodes;
                 DELETE point WHERE content_id IN $contents RETURN NONE;
                 DELETE content WHERE source IN $episodes RETURN NONE;
                 DELETE episode WHERE podcast = $podcast RETURN NONE;
                 DELETE $podcast RETURN NONE;
                 COMMIT;",
            )
            .bind(("podcast", RecordId::new("podcast", podcast_id.to_owned())))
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
    fn groups_episodes_and_persists_transcript_and_analysis() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path(), false).await.unwrap();
                let episode_id = "66112233445566778899aabb";
                let latest_id = "66112233445566778899aabc";
                let podcast_id = "66112233445566778899aaaa";
                let show = PodcastMetadata {
                    podcast_id: podcast_id.into(),
                    title: "测试节目".into(),
                    author: Some("制作团队".into()),
                    description: Some("节目简介".into()),
                    cover_url: None,
                };
                for (id, date) in [
                    (latest_id, "2026-12-02T10:00:00Z"),
                    (episode_id, "2026-12-01T10:00:00Z"),
                ] {
                    library
                        .save_imported_episode(
                            show.clone(),
                            &EpisodeMetadata {
                                episode_id: id.into(),
                                title: "测试单集".into(),
                                author: None,
                                description: Some("单集简介".into()),
                                cover_url: None,
                                published_at: Some(date.parse().unwrap()),
                                audio_url: "https://media.xyzcdn.net/test.m4a".into(),
                                audio_extension: "m4a".into(),
                                podcast: RecordId::new("podcast", podcast_id.to_owned()),
                            },
                        )
                        .await
                        .unwrap();
                }
                assert_eq!(library.list_podcasts().await.unwrap().len(), 1);
                let latest = library.open_podcast(podcast_id).await.unwrap();
                assert_eq!(latest.metadata.episode_id, latest_id);
                assert_eq!(
                    latest
                        .episodes
                        .iter()
                        .map(|episode| episode.episode_id.as_str())
                        .collect::<Vec<_>>(),
                    [latest_id, episode_id]
                );
                let initial = library
                    .import_podcast(&xiaoyuzhou::source_url(episode_id))
                    .await
                    .unwrap();
                assert_eq!(initial.metadata.episode_id, episode_id);
                assert_eq!(initial.episodes.len(), 2);
                assert_eq!(initial.show.description.as_deref(), Some("节目简介"));
                assert_eq!(initial.metadata.description.as_deref(), Some("单集简介"));
                assert!(initial.transcript.is_none());
                assert!(initial.analysis.is_none());

                let segments = vec![TranscriptSegment {
                    start_secs: 178,
                    text: "第一段转录文本。".into(),
                }];
                library
                    .save_podcast_transcript(&initial.metadata, &segments)
                    .await
                    .unwrap();
                let after_transcript = library.open_episode(episode_id).await.unwrap();
                assert_eq!(
                    after_transcript.transcript.as_deref(),
                    Some(segments.as_slice())
                );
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

                let reopened = library.open_episode(episode_id).await.unwrap();
                assert_eq!(reopened.transcript.as_deref(), Some(segments.as_slice()));
                assert_eq!(reopened.analysis, Some(expected_analysis));

                library.delete_episode(episode_id).await.unwrap();
                assert!(library.open_episode(episode_id).await.is_err());
                assert!(library.episode_content(episode_id).await.unwrap().is_none());
                assert!(library.list_points().await.unwrap().is_empty());

                let remaining = library.open_podcast(podcast_id).await.unwrap();
                assert_eq!(remaining.episodes.len(), 1);
                library
                    .save_podcast_transcript(&remaining.metadata, &segments)
                    .await
                    .unwrap();
                let empty_analysis = PodcastAnalysis {
                    points: Vec::new(),
                    summary: "只有摘要。".into(),
                };
                let analyzed = library
                    .save_podcast_analysis(latest_id, empty_analysis.clone())
                    .await
                    .unwrap();
                assert_eq!(analyzed.analysis, Some(empty_analysis));

                library.delete_podcast(podcast_id).await.unwrap();
                assert!(library.open_episode(latest_id).await.is_err());
                assert!(library.episode_content(latest_id).await.unwrap().is_none());
                assert!(library.list_podcasts().await.unwrap().is_empty());
                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

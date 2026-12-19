use std::sync::Arc;

use serde::Serialize;
use surrealdb::types::{Datetime, RecordId, SurrealValue};

use crate::podcast::{
    EpisodeContext, ExtractProgress, TranscriptSegment,
    analysis::{self, PodcastAnalysis},
    format_transcript, transcribe, xiaoyuzhou,
};

use super::{
    Library, PointRetention, database_error,
    points::DETACH_POINT_SOURCES,
    topics::{TOPIC_GUARD, TOPIC_WRITE},
    write_transaction,
};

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

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct EpisodeRow {
    #[surreal(flatten)]
    metadata: EpisodeMetadata,
    transcript: Option<Vec<TranscriptSegment>>,
    summary: Option<String>,
    points: Vec<String>,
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
            .query("SELECT *, <string> record::id(id) AS podcast_id FROM podcast ORDER BY title, podcast_id;")
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(super) async fn find_podcast_metadata(
        &self,
        record: RecordId,
    ) -> Result<Option<PodcastMetadata>, String> {
        self.db
            .query("SELECT *, <string> record::id(id) AS podcast_id FROM ONLY $podcast;")
            .bind(("podcast", record))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    async fn episodes(&self, podcast: RecordId) -> Result<Vec<EpisodeListItem>, String> {
        self.db
            .query(
                "SELECT <string> record::id(id) AS episode_id, title, published_at FROM episode
                WHERE podcast = $podcast ORDER BY published_at DESC, episode_id DESC;",
            )
            .bind(("podcast", podcast))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    async fn episode_preview(&self, episode_id: &str) -> Result<Option<PodcastEpisode>, String> {
        if !xiaoyuzhou::is_episode_id(episode_id) {
            return Err("无效的小宇宙单集 ID。".into());
        }
        let episode: Option<EpisodeRow> = self
            .db
            .query(
                "SELECT *, <string> record::id(id) AS episode_id,
                    (SELECT VALUE content FROM point WHERE source = $parent.id ORDER BY position) AS points
                 FROM ONLY $episode;",
            )
            .bind(("episode", RecordId::new("episode", episode_id.to_owned())))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        let Some(episode) = episode else {
            return Ok(None);
        };
        let show = self
            .find_podcast_metadata(episode.metadata.podcast.clone())
            .await?
            .ok_or("这期单集所属的节目已从书库删除。")?;
        let episodes = self.episodes(episode.metadata.podcast.clone()).await?;
        let analysis = episode.summary.map(|summary| PodcastAnalysis {
            summary,
            points: episode.points,
        });
        Ok(Some(PodcastEpisode {
            metadata: episode.metadata,
            show,
            episodes,
            transcript: episode.transcript,
            analysis,
        }))
    }

    async fn find_episode(&self, episode_id: &str) -> Result<Option<PodcastEpisode>, String> {
        let _access = self.access.lock().await;
        self.episode_preview(episode_id).await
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
        self.episode_preview(&episode.episode_id)
            .await?
            .ok_or_else(|| "书库中没有这期播客。".into())
    }

    async fn save_imported_episode(
        &self,
        show: PodcastMetadata,
        episode: &EpisodeMetadata,
    ) -> Result<(), String> {
        self.db
            .query(
                "BEGIN;
                 UPSERT $podcast SET title = $show.title,
                    author = $show.author ?? author, description = $show.description ?? description,
                    cover_url = $show.cover_url ?? cover_url RETURN NONE;
                 CREATE $record SET title = $episode.title, author = $episode.author,
                     description = $episode.description, cover_url = $episode.cover_url,
                     published_at = $episode.published_at, audio_url = $episode.audio_url,
                     audio_extension = $episode.audio_extension, podcast = $episode.podcast RETURN NONE;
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
        self.episode_preview(&latest.episode_id)
            .await?
            .ok_or_else(|| "书库中没有这期播客。".into())
    }

    pub async fn open_episode(&self, episode_id: &str) -> Result<PodcastEpisode, String> {
        self.find_episode(episode_id)
            .await?
            .ok_or_else(|| "书库中没有这期播客。".into())
    }

    pub async fn extract_podcast(
        &self,
        episode_id: &str,
        transcript_only: bool,
        report: Arc<dyn Fn(ExtractProgress) + Send + Sync>,
    ) -> Result<PodcastEpisode, String> {
        let _import = self.podcast_import.lock().await;
        let podcast = self
            .find_episode(episode_id)
            .await?
            .ok_or("书库中没有这期播客。")?;

        if (transcript_only
            && podcast
                .transcript
                .as_ref()
                .is_some_and(|items| !items.is_empty()))
            || (!transcript_only && podcast.analysis.is_some())
        {
            return Ok(podcast);
        }

        let api_key = self.resolve_gemini_api_key().await?;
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

            self.save_podcast_transcript(episode_id, &segments).await?;
            segments
        };

        if transcript_only {
            return self.open_episode(episode_id).await;
        }

        report(ExtractProgress::Analyzing);
        let transcript = format_transcript(&segments);
        let analysis = analysis::analyze(api_key.clone(), &context, &transcript).await?;
        self.save_podcast_analysis(episode_id, analysis, Some(api_key))
            .await
    }

    pub(super) async fn save_podcast_transcript(
        &self,
        episode_id: &str,
        segments: &[TranscriptSegment],
    ) -> Result<(), String> {
        let _access = self.access.lock().await;
        let updated: Vec<RecordId> = self
            .db
            .query("UPDATE $episode SET transcript = $transcript WHERE transcript = NONE RETURN VALUE id;")
            .bind(("episode", RecordId::new("episode", episode_id.to_owned())))
            .bind(("transcript", segments.to_vec()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        if updated.is_empty() {
            return Err("这期播客已从书库删除或已完成转录。".into());
        }
        Ok(())
    }

    pub(super) async fn save_podcast_analysis(
        &self,
        episode_id: &str,
        analysis: PodcastAnalysis,
        api_key: Option<String>,
    ) -> Result<PodcastEpisode, String> {
        self.save_source_analysis(
            RecordId::new("episode", episode_id.to_owned()),
            analysis.summary,
            &analysis.points,
            api_key,
        )
        .await?;
        self.find_episode(episode_id)
            .await?
            .ok_or_else(|| "这期播客已从书库删除。".into())
    }

    pub async fn delete_episode(
        &self,
        episode_id: &str,
        point_retention: PointRetention,
    ) -> Result<(), String> {
        if !xiaoyuzhou::is_episode_id(episode_id) {
            return Err("无效的小宇宙单集 ID。".into());
        }
        let _import = self.podcast_import.lock().await;
        let _access = self.access.lock().await;
        let episode = RecordId::new("episode", episode_id.to_owned());
        let podcast: Option<RecordId> = self
            .db
            .query("SELECT VALUE podcast FROM ONLY $episode;")
            .bind(("episode", episode.clone()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        let podcast = podcast.ok_or("书库中没有这期播客。")?;
        let delete_points = point_retention.delete_statement();
        let mutation = self
            .source_topic_deletion(
                "SELECT VALUE id FROM $source_record",
                episode.clone(),
                point_retention,
            )
            .await?;
        write_transaction(|| {
            self.db
                .query(format!(
                    "BEGIN; {TOPIC_GUARD}
                 LET $sources = [$episode];
                 {delete_points}
                 {DETACH_POINT_SOURCES}
                 DELETE $episode RETURN NONE;
                 LET $remaining = SELECT VALUE id FROM episode WHERE podcast = $podcast LIMIT 1;
                 IF array::len($remaining) = 0 {{
                    DELETE $podcast RETURN NONE;
                 }};
                 {TOPIC_WRITE} COMMIT;"
                ))
                .bind(("topic_revision", mutation.revision))
                .bind(("topic_updates", mutation.updates()))
                .bind(("topic_changed", mutation.dirty))
                .bind(("episode", episode.clone()))
                .bind(("podcast", podcast.clone()))
        })
        .await
    }

    pub async fn delete_podcast(
        &self,
        podcast_id: &str,
        point_retention: PointRetention,
    ) -> Result<(), String> {
        if !xiaoyuzhou::is_episode_id(podcast_id) {
            return Err("无效的小宇宙节目 ID。".into());
        }
        let _import = self.podcast_import.lock().await;
        let _access = self.access.lock().await;
        let delete_points = point_retention.delete_statement();
        let mutation = self
            .source_topic_deletion(
                "SELECT VALUE id FROM episode WHERE podcast = $source_record",
                RecordId::new("podcast", podcast_id.to_owned()),
                point_retention,
            )
            .await?;
        write_transaction(|| {
            self.db
                .query(format!(
                    "BEGIN; {TOPIC_GUARD}
                 LET $sources = SELECT VALUE id FROM episode WHERE podcast = $podcast;
                 {delete_points}
                 {DETACH_POINT_SOURCES}
                 DELETE episode WHERE podcast = $podcast RETURN NONE;
                 DELETE $podcast RETURN NONE;
                 {TOPIC_WRITE} COMMIT;"
                ))
                .bind(("topic_revision", mutation.revision))
                .bind(("topic_updates", mutation.updates()))
                .bind(("topic_changed", mutation.dirty))
                .bind(("podcast", RecordId::new("podcast", podcast_id.to_owned())))
        })
        .await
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
                assert!(library.find_episode(episode_id).await.unwrap().is_none());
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

                let expected_analysis = PodcastAnalysis {
                    points: vec!["要点一".into(), "要点二".into(), "要点三".into()],
                    summary: "播客核心摘要。".into(),
                };
                assert!(
                    library
                        .save_podcast_analysis(episode_id, expected_analysis.clone(), None)
                        .await
                        .is_err()
                );

                let segments = vec![TranscriptSegment {
                    start_secs: 178,
                    text: "第一段转录文本。".into(),
                }];
                library
                    .save_podcast_transcript(episode_id, &segments)
                    .await
                    .unwrap();
                let after_transcript = library.open_episode(episode_id).await.unwrap();
                assert_eq!(
                    after_transcript.transcript.as_deref(),
                    Some(segments.as_slice())
                );
                assert!(after_transcript.analysis.is_none());

                let after_analysis = library
                    .save_podcast_analysis(episode_id, expected_analysis.clone(), None)
                    .await
                    .unwrap();
                assert_eq!(after_analysis.analysis, Some(expected_analysis.clone()));

                let reopened = library.open_episode(episode_id).await.unwrap();
                assert_eq!(reopened.transcript.as_deref(), Some(segments.as_slice()));
                assert_eq!(reopened.analysis, Some(expected_analysis.clone()));

                library
                    .delete_episode(episode_id, PointRetention::KeepAll)
                    .await
                    .unwrap();
                assert!(library.open_episode(episode_id).await.is_err());
                let retained = library.list_points().await.unwrap();
                assert_eq!(retained.len(), 3);
                assert!(
                    retained
                        .iter()
                        .all(|point| point.status == "inbox" && point.source_deleted)
                );

                let remaining = library.open_podcast(podcast_id).await.unwrap();
                assert_eq!(remaining.episodes.len(), 1);
                library
                    .save_podcast_transcript(latest_id, &segments)
                    .await
                    .unwrap();
                let empty_analysis = PodcastAnalysis {
                    points: Vec::new(),
                    summary: "只有摘要。".into(),
                };
                let analyzed = library
                    .save_podcast_analysis(latest_id, empty_analysis.clone(), None)
                    .await
                    .unwrap();
                assert_eq!(analyzed.analysis, Some(empty_analysis));

                library
                    .save_imported_episode(show, &initial.metadata)
                    .await
                    .unwrap();
                library
                    .save_podcast_transcript(episode_id, &segments)
                    .await
                    .unwrap();
                library
                    .save_podcast_analysis(episode_id, expected_analysis, None)
                    .await
                    .unwrap();

                let new_points: Vec<_> = library
                    .list_points()
                    .await
                    .unwrap()
                    .into_iter()
                    .filter(|point| !point.source_deleted)
                    .collect();
                assert_eq!(new_points.len(), 3);
                let useful = library
                    .update_point_status(&new_points[0].point_id, "useful")
                    .await
                    .unwrap();
                library
                    .update_point_status(&new_points[1].point_id, "skipped")
                    .await
                    .unwrap();
                library
                    .delete_podcast(podcast_id, PointRetention::KeepUseful)
                    .await
                    .unwrap();
                assert!(library.open_episode(latest_id).await.is_err());
                assert!(library.open_episode(episode_id).await.is_err());
                let after_deletion = library.list_points().await.unwrap();
                assert_eq!(after_deletion.len(), 4);
                assert!(after_deletion.iter().all(|point| point.source_deleted));
                assert!(
                    after_deletion
                        .iter()
                        .any(|point| point.point_id == useful.point_id && point.status == "useful")
                );
                assert!(
                    retained
                        .iter()
                        .all(|original| after_deletion.contains(original))
                );
                assert!(library.list_podcasts().await.unwrap().is_empty());
                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

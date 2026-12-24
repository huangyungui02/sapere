use std::{
    collections::HashMap,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue, Table, Value};

use crate::{
    database::{
        Library, database_error,
        topics::{TOPIC_GUARD, TOPIC_WRITE, TopicPoint},
        write_transaction,
    },
    podcast::TranscriptSegment,
    providers::models::EmbeddingModel,
};

use super::merges::MergedSourcePoint;

const MIN_POINT_SIMILARITY: f64 = 0.9;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PointRetention {
    KeepAll,
    KeepCurated,
    DeleteAll,
}

impl PointRetention {
    pub(in crate::database) fn delete_statement(self) -> &'static str {
        match self {
            Self::KeepAll => "",
            Self::KeepCurated => {
                "DELETE point WHERE source IN $sources AND status != 'curated' RETURN NONE;"
            }
            Self::DeleteAll => "DELETE point WHERE source IN $sources RETURN NONE;",
        }
    }
}

pub(in crate::database) const DETACH_POINT_SOURCES: &str = "
    UPDATE point SET
        source_snapshot = IF record::tb(source) = 'chapter' {
            {
                kind: 'book',
                id: <string> record::id(source.book),
                title: source.book.title,
                subtitle: source.title,
                chapter_number: source.number,
                creator: IF array::len(source.book.authors) > 0 {
                    array::join(source.book.authors, '、')
                } ELSE { NONE }
            }
        } ELSE IF record::tb(source) = 'youtube_video' {
            { kind: 'video', id: <string> record::id(source), title: source.channel.name, subtitle: source.title, creator: source.channel.name }
        } ELSE {
            {
                kind: 'podcast',
                id: <string> record::id(source),
                title: source.podcast.title,
                subtitle: source.title,
                creator: source.author ?? source.podcast.author
            }
        },
        source = NONE
    WHERE source IN $sources RETURN NONE;";

pub(in crate::database) const POINT_SOURCE_FIELDS: &str =
    "(source = NONE AND is_merge != true) AS source_deleted,
    IF is_merge = true { 'merged' }
        ELSE IF source = NONE { source_snapshot.kind ?? 'podcast' }
        ELSE IF record::tb(source) = 'chapter' { 'book' } ELSE IF record::tb(source) = 'youtube_video' { 'video' } ELSE { 'podcast' } AS source_kind,
    IF is_merge = true { <string> record::id(id) }
        ELSE IF source = NONE { source_snapshot.id }
        ELSE IF record::tb(source) = 'chapter' { <string> record::id(source.book ?? source) }
        ELSE { <string> record::id(source) } AS source_id,
    (IF is_merge = true { '合并卡片' }
        ELSE IF source = NONE { source_snapshot.title }
        ELSE IF record::tb(source) = 'chapter' { source.book.title }
        ELSE IF record::tb(source) = 'youtube_video' { source.channel.name } ELSE { source.podcast.title }) ?? '原文已被删除' AS source_title,
    source.number ?? source_snapshot.chapter_number AS chapter_number,
    source.title ?? source_snapshot.subtitle AS source_subtitle,
    IF source = NONE { source_snapshot.creator } ELSE IF record::tb(source) = 'chapter' {
        IF array::len(source.book.authors) > 0 {
            array::join(source.book.authors, '、')
        } ELSE { NONE }
    } ELSE IF record::tb(source) = 'youtube_video' { source.channel.name } ELSE { source.author ?? source.podcast.author } AS source_creator";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct PointMessage {
    pub(crate) role: String,
    pub(crate) content: String,
    pub(crate) created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct Point {
    pub(crate) point_id: String,
    #[serde(skip)]
    source: Option<RecordId>,
    pub(crate) merged_into: Option<String>,
    pub(crate) topic_id: Option<String>,
    pub(crate) source_kind: String,
    pub(crate) source_id: String,
    pub(crate) source_deleted: bool,
    pub(crate) chapter_number: Option<u32>,
    pub(crate) source_title: String,
    pub(crate) source_subtitle: Option<String>,
    pub(crate) source_creator: Option<String>,
    pub(crate) content: String,
    pub(crate) status: String,
    pub(crate) position: u32,
    pub(crate) created_at: i64,
    pub(crate) reviewed_at: Option<i64>,
    pub(crate) messages: Vec<PointMessage>,
}

#[derive(Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct SimilarPoint {
    pub(super) point_id: String,
    similarity: f64,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct PointEmbedding {
    embedding: Option<Vec<f64>>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PointSource {
    Deleted,
    Merged {
        points: Vec<MergedSourcePoint>,
    },
    BookChapter {
        book_id: String,
        book_title: String,
        authors: Vec<String>,
        directory: PathBuf,
        chapter_number: u32,
        chapter_title: String,
        markdown: String,
    },
    Video {
        video_id: String,
        title: String,
        channel: String,
        transcript: Vec<TranscriptSegment>,
    },
    Podcast {
        episode_id: String,
        title: String,
        show_title: Option<String>,
        author: Option<String>,
        transcript: Vec<TranscriptSegment>,
    },
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterSourceRow {
    title: String,
    number: u32,
    markdown: String,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct EpisodeSourceRow {
    episode_id: String,
    title: String,
    podcast: RecordId,
    author: Option<String>,
    transcript: Option<Vec<TranscriptSegment>>,
}

pub(in crate::database) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

async fn point_embeddings(
    embedding_model: Option<EmbeddingModel>,
    points: &[String],
) -> Vec<Vec<f64>> {
    let Some(model) = embedding_model.filter(|_| !points.is_empty()) else {
        return Vec::new();
    };
    let result = model.embed_points(points).await;
    match result {
        Ok(embeddings) => embeddings,
        Err(error) => {
            eprintln!("无法生成知识卡片向量：{error}");
            Vec::new()
        }
    }
}

impl Library {
    pub(in crate::database) async fn append_source_points(
        &self,
        source: RecordId,
        points: &[String],
        embedding_model: Option<EmbeddingModel>,
    ) -> Result<(), String> {
        let embeddings = point_embeddings(embedding_model, points).await;
        let _access = self.access.lock().await;
        let created_at = now_millis();
        write_transaction(|| {
            self.db.query(
                "BEGIN;
                 IF (SELECT VALUE id FROM ONLY $source) = NONE { THROW '这项资料已被删除。'; };
                 LET $existing = SELECT content, position FROM point WHERE source = $source ORDER BY position DESC;
                 LET $start = ($existing[0].position ?? -1) + 1;
                 FOR $index IN array::range(0, array::len($points)) {
                     IF $points[$index] NOT IN $existing.content {
                         CREATE type::record('point', <string> rand::uuid()) SET
                             source = $source, content = $points[$index],
                             embedding = $embeddings[$index], position = $start + $index,
                             status = 'pending', created_at = $created_at, messages = [] RETURN NONE;
                     };
                 };
                 COMMIT;",
            )
            .bind(("source", source.clone()))
            .bind(("points", points.to_vec()))
            .bind(("embeddings", embeddings.clone()))
            .bind(("created_at", created_at))
        })
        .await
    }

    pub(in crate::database) async fn append_curated_source_point(
        &self,
        source: RecordId,
        content: String,
        embedding_model: Option<EmbeddingModel>,
    ) -> Result<(), String> {
        let embedding = point_embeddings(embedding_model, std::slice::from_ref(&content))
            .await
            .into_iter()
            .next();
        let _access = self.access.lock().await;
        let existing: Vec<TopicPoint> = self
            .db
            .query(
                "SELECT id, topic, status, merged_into, is_merge, embedding FROM point
             WHERE source = $source AND content = $content LIMIT 1;",
            )
            .bind(("source", source.clone()))
            .bind(("content", content.clone()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        let existing = existing.into_iter().next();
        if existing
            .as_ref()
            .is_some_and(|point| point.active() || point.merged_into.is_some())
        {
            return Ok(());
        }
        let embedding = existing
            .as_ref()
            .and_then(|point| point.embedding.clone())
            .or(embedding);
        let mut mutation = self.topic_mutation().await?;
        let topic = mutation.match_embedding(embedding.as_deref());
        mutation.add(topic.as_ref(), embedding.as_deref())?;
        let timestamp = now_millis();
        let record = existing.map(|point| point.id);
        write_transaction(|| self.db.query(format!(
            "BEGIN; {TOPIC_GUARD}
             IF (SELECT VALUE id FROM ONLY $source) = NONE {{ THROW '这项资料已被删除。'; }};
             IF $existing != NONE {{
                 UPDATE $existing SET status = 'curated', reviewed_at = $timestamp,
                     topic = $topic, embedding = $embedding RETURN NONE;
             }} ELSE {{
                 LET $last = SELECT position FROM point WHERE source = $source ORDER BY position DESC LIMIT 1;
                 CREATE type::record('point', <string> rand::uuid()) SET
                     source = $source, content = $content, embedding = $embedding,
                     position = ($last[0].position ?? -1) + 1, status = 'curated',
                     topic = $topic, created_at = $timestamp, reviewed_at = $timestamp, messages = [] RETURN NONE;
             }};
             {TOPIC_WRITE} COMMIT;"
        ))
        .bind(("source", source.clone()))
        .bind(("content", content.clone()))
        .bind(("existing", record.clone()))
        .bind(("embedding", embedding.clone()))
        .bind(("topic", topic.clone()))
        .bind(("timestamp", timestamp))
        .bind(("topic_revision", mutation.revision))
        .bind(("topic_updates", mutation.updates()))
        .bind(("topic_changed", mutation.dirty)))
        .await
    }

    pub async fn list_points(&self) -> Result<Vec<Point>, String> {
        let _access = self.access.lock().await;
        let mut points = self
            .select_points(Value::Table(Table::new("point")))
            .await?;
        sort_points(&mut points);
        Ok(points)
    }

    pub async fn list_similar_points(
        &self,
        point_id: &str,
    ) -> Result<Option<Vec<SimilarPoint>>, String> {
        let _vectors = self.vector_guard()?;
        validate_point_id(point_id)?;
        let record = RecordId::new("point", point_id.to_owned());
        let _access = self.access.lock().await;
        let row: Option<PointEmbedding> = self
            .db
            .query("SELECT embedding FROM $record WHERE merged_into = NONE;")
            .bind(("record", record.clone()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        let Some(embedding) = row.and_then(|row| row.embedding) else {
            return Ok(None);
        };
        let matches = self
            .db
            .query(
                "SELECT * FROM (
                     SELECT <string> record::id(id) AS point_id,
                         vector::similarity::cosine(embedding, $embedding) AS similarity
                     FROM point
                     WHERE status = 'curated' AND merged_into = NONE AND id != $record AND embedding != NONE
                 ) WHERE similarity >= $minimum
                 ORDER BY similarity DESC, point_id ASC;",
            )
            .bind(("record", record))
            .bind(("embedding", embedding))
            .bind(("minimum", MIN_POINT_SIMILARITY))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        Ok(Some(matches))
    }

    pub async fn update_point_status(&self, point_id: &str, status: &str) -> Result<Point, String> {
        let _vectors = self.vector_guard()?;
        validate_point_id(point_id)?;
        let status = validate_status(status)?;
        let reviewed_at = if status == "pending" {
            None
        } else {
            Some(now_millis())
        };
        let _access = self.access.lock().await;
        let record = RecordId::new("point", point_id.to_owned());
        let mut mutation = self.topic_mutation().await?;
        let point = self
            .topic_points(Value::RecordId(record.clone()))
            .await?
            .pop()
            .ok_or("找不到这条知识卡片。")?;
        if point.merged_into.is_none() && point.status != status {
            mutation.remove(&point)?;
            let topic = if status == "curated" {
                let topic = mutation.match_embedding(point.embedding.as_deref());
                mutation.add(topic.as_ref(), point.embedding.as_deref())?;
                topic
            } else {
                None
            };
            write_transaction(|| self.db.query(format!("BEGIN; {TOPIC_GUARD}
                LET $updated = UPDATE $record SET status = $status, reviewed_at = $reviewed_at, topic = $topic
                    WHERE merged_into = NONE RETURN VALUE id;
                IF array::len($updated) != 1 {{ THROW '卡片已更新，请重试。'; }};
                {TOPIC_WRITE} COMMIT;"))
                .bind(("record", record.clone())).bind(("status", status.to_owned()))
                .bind(("reviewed_at", reviewed_at)).bind(("topic", topic.clone()))
                .bind(("topic_revision", mutation.revision)).bind(("topic_updates", mutation.updates()))
                .bind(("topic_changed", mutation.dirty))).await?;
        }
        self.find_point(point_id)
            .await?
            .ok_or_else(|| "找不到这条知识卡片。".into())
    }

    pub async fn delete_point(&self, point_id: &str) -> Result<(), String> {
        let _vectors = self.vector_guard()?;
        validate_point_id(point_id)?;
        let lock = self
            .chat_lock(RecordId::new("point", point_id.to_owned()))
            .await;
        let _chat = lock.lock().await;
        let _access = self.access.lock().await;
        let record = RecordId::new("point", point_id.to_owned());
        let mut mutation = self.topic_mutation().await?;
        let point = self
            .topic_points(Value::RecordId(record.clone()))
            .await?
            .pop();
        if let Some(point) =
            point.filter(|point| point.merged_into.is_none() && point.is_merge != Some(true))
        {
            mutation.remove(&point)?;
            mutation.dirty = true;
            write_transaction(|| {
                self.db
                    .query(format!(
                        "BEGIN; {TOPIC_GUARD}
                DELETE $record WHERE merged_into = NONE AND is_merge != true RETURN NONE;
                {TOPIC_WRITE} COMMIT;"
                    ))
                    .bind(("record", record.clone()))
                    .bind(("topic_revision", mutation.revision))
                    .bind(("topic_updates", mutation.updates()))
                    .bind(("topic_changed", mutation.dirty))
            })
            .await?;
        }
        Ok(())
    }

    pub async fn get_point_source(&self, point_id: &str) -> Result<PointSource, String> {
        validate_point_id(point_id)?;
        let _access = self.access.lock().await;
        let point = self
            .find_point(point_id)
            .await?
            .ok_or_else(|| "找不到这条知识卡片。".to_owned())?;
        self.load_point_source(&point).await
    }

    pub(super) async fn select_points(&self, target: Value) -> Result<Vec<Point>, String> {
        self.db
            .query(format!(
                "SELECT source, content, status, position ?? 0 AS position,
                    IF merged_into != NONE {{ <string> record::id(merged_into) }} ELSE {{ NONE }} AS merged_into,
                    IF topic != NONE {{ <string> record::id(topic) }} ELSE {{ NONE }} AS topic_id,
                    created_at, reviewed_at, messages, <string> record::id(id) AS point_id,
                    {POINT_SOURCE_FIELDS} FROM $target;"
            ))
            .bind(("target", target))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(super) async fn find_point(&self, point_id: &str) -> Result<Option<Point>, String> {
        Ok(self
            .select_points(Value::RecordId(RecordId::new("point", point_id.to_owned())))
            .await?
            .into_iter()
            .next())
    }

    pub(super) async fn save_point_messages(
        &self,
        point_id: &str,
        messages: Vec<PointMessage>,
    ) -> Result<Point, String> {
        let _access = self.access.lock().await;
        self.db
            .query("UPDATE $record SET messages = $messages RETURN NONE;")
            .bind(("record", RecordId::new("point", point_id.to_owned())))
            .bind(("messages", messages))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        self.find_point(point_id)
            .await?
            .ok_or_else(|| "这条知识卡片已删除。".into())
    }

    pub(super) async fn load_point_source(&self, point: &Point) -> Result<PointSource, String> {
        if point.source_kind == "merged" {
            let points = self
                .db
                .query(
                    "SELECT <string> record::id(id) AS point_id, content, created_at FROM point
                     WHERE merged_into = $record ORDER BY created_at, point_id;",
                )
                .bind(("record", RecordId::new("point", point.point_id.clone())))
                .await
                .and_then(|mut response| response.take(0))
                .map_err(database_error)?;
            return Ok(PointSource::Merged { points });
        }
        let Some(source) = &point.source else {
            return Ok(PointSource::Deleted);
        };
        match source.table.as_str() {
            "chapter" => {
                let chapter: Option<ChapterSourceRow> = self
                    .db
                    .select(source.clone())
                    .await
                    .map_err(database_error)?;
                let Some(chapter) = chapter else {
                    return Ok(PointSource::Deleted);
                };
                let Some(book) = self.find(&point.source_id).await? else {
                    return Ok(PointSource::Deleted);
                };
                Ok(PointSource::BookChapter {
                    directory: self.books.join(&book.book_id),
                    book_id: book.book_id,
                    book_title: book.title,
                    authors: book.authors,
                    chapter_number: chapter.number,
                    chapter_title: chapter.title,
                    markdown: chapter.markdown,
                })
            }
            "episode" => {
                let episode: Option<EpisodeSourceRow> = self
                    .db
                    .query("SELECT <string> record::id(id) AS episode_id, title, podcast, author, transcript FROM ONLY $episode;")
                    .bind(("episode", source.clone()))
                    .await
                    .and_then(|mut response| response.take(0))
                    .map_err(database_error)?;
                let Some(episode) = episode else {
                    return Ok(PointSource::Deleted);
                };
                let Some(show) = self.find_podcast_metadata(episode.podcast).await? else {
                    return Ok(PointSource::Deleted);
                };
                Ok(PointSource::Podcast {
                    episode_id: episode.episode_id,
                    title: episode.title,
                    show_title: Some(show.title),
                    author: episode.author.or(show.author),
                    transcript: episode.transcript.unwrap_or_default(),
                })
            }
            "youtube_video" => {
                let video = self.open_youtube_video(&point.source_id).await?;
                Ok(PointSource::Video {
                    video_id: video.video_id,
                    title: video.title,
                    channel: video.channel,
                    transcript: video.transcript.unwrap_or_default(),
                })
            }
            _ => Err("不支持的知识卡片来源类型。".into()),
        }
    }
}

fn sort_points(points: &mut [Point]) {
    let mut source_latest: HashMap<(&str, &str), i64> = HashMap::new();
    for point in points.iter() {
        let entry = source_latest
            .entry((point.source_kind.as_str(), point.source_id.as_str()))
            .or_insert(point.created_at);
        if point.created_at > *entry {
            *entry = point.created_at;
        }
    }
    let latest_owned: HashMap<(String, String), i64> = source_latest
        .into_iter()
        .map(|((kind, id), ts)| ((kind.to_owned(), id.to_owned()), ts))
        .collect();
    points.sort_by(|a, b| {
        let a_latest = latest_owned
            .get(&(a.source_kind.clone(), a.source_id.clone()))
            .copied()
            .unwrap_or(a.created_at);
        let b_latest = latest_owned
            .get(&(b.source_kind.clone(), b.source_id.clone()))
            .copied()
            .unwrap_or(b.created_at);
        b_latest
            .cmp(&a_latest)
            .then_with(|| a.source_kind.cmp(&b.source_kind))
            .then_with(|| a.source_id.cmp(&b.source_id))
            .then_with(|| {
                a.chapter_number
                    .unwrap_or(0)
                    .cmp(&b.chapter_number.unwrap_or(0))
            })
            .then_with(|| a.position.cmp(&b.position))
    });
}

pub(super) fn validate_point_id(point_id: &str) -> Result<(), String> {
    if !point_id.is_empty()
        && point_id.len() <= 128
        && point_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        return Ok(());
    }
    Err("无效的知识卡片 ID。".into())
}

fn validate_status(status: &str) -> Result<&str, String> {
    match status {
        "pending" | "curated" | "uncurated" => Ok(status),
        _ => Err("无效的知识卡片状态。".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        epub::analysis::ImportPlan, providers::gemini::EMBEDDING_DIMENSIONS, tests::toc_fixture,
    };

    async fn offline(_: serde_json::Value) -> Result<ImportPlan, String> {
        Err("offline".into())
    }

    #[test]
    fn manual_points_are_curated_and_duplicate_pending_points_are_promoted() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path(), false).await.unwrap();
                let book = library
                    .import(toc_fixture(false), "sample.epub".into(), offline)
                    .await
                    .unwrap();
                let ids: Vec<RecordId> = library
                    .db
                    .query("SELECT VALUE id FROM chapter WHERE book = $book ORDER BY number;")
                    .bind(("book", RecordId::new("book", book.book.book_id)))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                let source = ids[0].clone();
                library
                    .append_source_points(source.clone(), &["待回顾".into()], None)
                    .await
                    .unwrap();
                library
                    .append_curated_source_point(source.clone(), "手动添加".into(), None)
                    .await
                    .unwrap();
                library
                    .append_curated_source_point(source.clone(), "待回顾".into(), None)
                    .await
                    .unwrap();
                library
                    .append_curated_source_point(source, "手动添加".into(), None)
                    .await
                    .unwrap();
                let points = library.list_points().await.unwrap();
                assert_eq!(points.len(), 2);
                assert!(
                    points
                        .iter()
                        .all(|point| point.status == "curated" && point.reviewed_at.is_some())
                );
            }))
            .unwrap();
    }

    #[test]
    fn creates_lists_updates_sources_and_cascades_points() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path(), false).await.unwrap();

                let book = library
                    .import(toc_fixture(false), "sample.epub".into(), offline)
                    .await
                    .unwrap();
                let book_id = book.book.book_id.clone();

                let ids: Vec<RecordId> = library
                    .db
                    .query("SELECT VALUE id FROM chapter WHERE book = $book ORDER BY number;")
                    .bind(("book", RecordId::new("book", book_id.clone())))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();

                library
                    .append_source_points(
                        ids[0].clone(),
                        &["第一条书籍要点。".into(), "第二条书籍要点。".into()],
                        None,
                    )
                    .await
                    .unwrap();

                let episode_id = "66112233445566778899aabb";
                let podcast_id = "66112233445566778899aaaa";
                library
                    .db
                    .query(
                        "CREATE $podcast SET title = '测试节目', author = '主播甲' RETURN NONE;
                         CREATE $episode CONTENT {
                            podcast: $podcast,
                            title: '测试单集',
                            audio_extension: 'm4a',
                            audio_url: 'https://example.com/episode.m4a'
                         } RETURN NONE;",
                    )
                    .bind(("podcast", RecordId::new("podcast", podcast_id.to_owned())))
                    .bind(("episode", RecordId::new("episode", episode_id.to_owned())))
                    .await
                    .unwrap()
                    .check()
                    .unwrap();

                library
                    .save_podcast_transcript(
                        episode_id,
                        &[TranscriptSegment {
                            start_secs: 10,
                            text: "这是一段播客转录。".into(),
                        }],
                    )
                    .await
                    .unwrap();

                let episode_record = RecordId::new("episode", episode_id.to_owned());
                library.save_source_summary(episode_record.clone(), "播客摘要。").await.unwrap();
                library.append_source_points(
                    episode_record.clone(),
                    &["第一条播客要点。".into(), "第二条播客要点。".into()],
                    None,
                ).await.unwrap();

                let points = library.list_points().await.unwrap();
                assert_eq!(points.len(), 4);
                assert!(points.iter().all(|p| p.status == "pending"));

                let book_point = points
                    .iter()
                    .find(|p| p.source_kind == "book" && p.position == 0)
                    .unwrap();
                assert_eq!(book_point.source.as_ref(), Some(&ids[0]));
                assert_eq!(book_point.source_title, book.book.title);
                assert_eq!(
                    book_point.source_subtitle.as_deref(),
                    Some(book.chapters[0].title.as_str())
                );

                let updated = library
                    .update_point_status(&book_point.point_id, "curated")
                    .await
                    .unwrap();
                assert_eq!(updated.status, "curated");
                assert!(updated.reviewed_at.is_some());

                let uncurated = library
                    .update_point_status(&book_point.point_id, "uncurated")
                    .await
                    .unwrap();
                assert_eq!(uncurated.status, "uncurated");
                assert!(uncurated.reviewed_at.is_some());

                let reverted = library
                    .update_point_status(&book_point.point_id, "pending")
                    .await
                    .unwrap();
                assert_eq!(reverted.status, "pending");
                assert!(reverted.reviewed_at.is_none());

                let saved = library
                    .save_point_messages(
                        &book_point.point_id,
                        vec![
                            PointMessage {
                                role: "user".into(),
                                content: "帮我理解".into(),
                                created_at: 1,
                            },
                            PointMessage {
                                role: "assistant".into(),
                                content: "这是解释。".into(),
                                created_at: 2,
                            },
                        ],
                    )
                    .await
                    .unwrap();
                assert_eq!(saved.messages.len(), 2);

                match library
                    .get_point_source(&book_point.point_id)
                    .await
                    .unwrap()
                {
                    PointSource::BookChapter {
                        book_id: src_book_id,
                        chapter_number,
                        markdown,
                        ..
                    } => {
                        assert_eq!(src_book_id, book_id);
                        assert_eq!(chapter_number, book.chapters[0].number);
                        assert!(!markdown.is_empty());
                    }
                    _ => panic!("expected book chapter source"),
                }

                let podcast_point = points
                    .iter()
                    .find(|p| p.source_kind == "podcast" && p.position == 0)
                    .unwrap();
                assert_eq!(podcast_point.source, Some(RecordId::new("episode", episode_id.to_owned())));
                assert_eq!(podcast_point.source_title, "测试节目");
                assert_eq!(podcast_point.source_subtitle.as_deref(), Some("测试单集"));
                assert_eq!(podcast_point.source_creator.as_deref(), Some("主播甲"));

                match library
                    .get_point_source(&podcast_point.point_id)
                    .await
                    .unwrap()
                {
                    PointSource::Podcast {
                        episode_id: src_ep_id,
                        transcript,
                        ..
                    } => {
                        assert_eq!(src_ep_id, episode_id);
                        assert_eq!(transcript.len(), 1);
                    }
                    _ => panic!("expected podcast source"),
                }

                let second_book_point = points
                    .iter()
                    .find(|p| p.source_kind == "book" && p.position == 1)
                    .unwrap();
                let other_podcast_point = points
                    .iter()
                    .find(|p| p.source_kind == "podcast" && p.position == 1)
                    .unwrap();
                assert!(
                    library
                        .list_similar_points(&book_point.point_id)
                        .await
                        .unwrap()
                        .is_none()
                );
                for (point, mut embedding, status) in [
                    (book_point, vec![1.0, 0.0], "curated"),
                    (second_book_point, vec![1.0, 0.0], "uncurated"),
                    (podcast_point, vec![9.0, 19.0_f64.sqrt()], "curated"),
                    (other_podcast_point, vec![0.89, (1.0_f64 - 0.89 * 0.89).sqrt()], "curated"),
                ] {
                    embedding.resize(EMBEDDING_DIMENSIONS, 0.0);
                    library
                        .db
                        .query("UPDATE $record SET embedding = $embedding, status = $status RETURN NONE;")
                        .bind(("record", RecordId::new("point", point.point_id.clone())))
                        .bind(("embedding", embedding))
                        .bind(("status", status))
                        .await
                        .unwrap()
                        .check()
                        .unwrap();
                }
                let matches = library
                    .list_similar_points(&book_point.point_id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(matches.len(), 1);
                assert_eq!(matches[0].point_id, podcast_point.point_id);
                assert!((matches[0].similarity - 0.9).abs() < 1e-9);

                library
                    .update_point_status(&second_book_point.point_id, "curated")
                    .await
                    .unwrap();
                let matches = library
                    .list_similar_points(&book_point.point_id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(matches.len(), 2);
                assert_eq!(matches[0].point_id, second_book_point.point_id);
                assert_eq!(matches[1].point_id, podcast_point.point_id);

                library
                    .delete_point(&second_book_point.point_id)
                    .await
                    .unwrap();
                assert_eq!(library.list_points().await.unwrap().len(), 3);

                assert_eq!(library.list_points().await.unwrap().iter().filter(|point| point.source_kind == "book").count(), 1);
                library.delete_point(&podcast_point.point_id).await.unwrap();
                library.append_source_points(episode_record.clone(), &["第二条播客要点。".into()], None).await.unwrap();
                assert_eq!(library.list_points().await.unwrap().len(), 2);
                assert_eq!(library.save_source_summary(episode_record, "重复写入的摘要。").await.unwrap(), "播客摘要。");
                let podcast = library.open_episode(episode_id).await.unwrap();
                assert_eq!(podcast.summary.as_deref(), Some("播客摘要。"));

                library.delete(&book_id, PointRetention::KeepCurated).await.unwrap();
                let after_book_delete = library.list_points().await.unwrap();
                assert_eq!(after_book_delete.len(), 2);
                let retained_book = after_book_delete.iter()
                    .find(|point| point.point_id == book_point.point_id).unwrap();
                assert_eq!(retained_book.status, "curated");
                assert_eq!(retained_book.source_kind, "book");
                assert_eq!(retained_book.source_id, book_id);
                assert_eq!(retained_book.source_title, book_point.source_title);
                assert_eq!(retained_book.source_subtitle, book_point.source_subtitle);
                assert_eq!(retained_book.chapter_number, book_point.chapter_number);
                assert_eq!(retained_book.source_creator, book_point.source_creator);
                assert!(retained_book.source_deleted);
                assert!(matches!(
                    library.get_point_source(&retained_book.point_id).await.unwrap(),
                    PointSource::Deleted
                ));

                library.delete_episode(episode_id, PointRetention::KeepCurated).await.unwrap();
                assert!(library.list_podcasts().await.unwrap().is_empty());
                let retained = library.list_points().await.unwrap();
                assert_eq!(retained.len(), 2);
                let retained_podcast = retained.iter()
                    .find(|point| point.point_id == other_podcast_point.point_id).unwrap();
                assert_eq!(retained_podcast.status, "curated");
                assert_eq!(retained_podcast.source_id, episode_id);
                assert_eq!(retained_podcast.source_title, "测试节目");
                assert_eq!(retained_podcast.source_subtitle.as_deref(), Some("测试单集"));
                assert_eq!(retained_podcast.source_creator.as_deref(), Some("主播甲"));
                assert!(retained_podcast.source_deleted);
                assert!(library.list_similar_points(&retained_podcast.point_id).await.unwrap().is_some());
                assert!(matches!(
                    library.get_point_source(&retained_podcast.point_id).await.unwrap(),
                    PointSource::Deleted
                ));
                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

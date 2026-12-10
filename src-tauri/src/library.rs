use std::{
    collections::HashMap,
    fs,
    future::Future,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use surrealdb::{
    Surreal,
    engine::any::{self, Any},
    opt::auth::Root,
    types::{RecordId, SurrealValue},
};
use tauri::async_runtime::Mutex;

use crate::{
    chapter_analysis::{self, ChapterAnalysis, ChapterSummary, ImportPlan},
    chapters::{self, Chapter},
    podcast_transcribe::{self, TranscribeContext, TranscribeProgress},
    xiaoyuzhou,
};

pub struct Library {
    db: Surreal<Any>,
    books: PathBuf,
    access: Mutex<()>,
    analysis_locks: Mutex<HashMap<(String, Option<u32>), Weak<Mutex<()>>>>,
    podcast_import: Mutex<()>,
}

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub struct Book {
    book_id: String,
    title: String,
    authors: Vec<String>,
    summary: Option<String>,
    text_characters: Option<u32>,
    ai_chapter_plan: Option<bool>,
}

#[derive(Serialize)]
pub struct BookPreview {
    #[serde(flatten)]
    book: Book,
    directory: PathBuf,
    chapters: Vec<Chapter>,
}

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

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterForAnalysis {
    id: RecordId,
    title: String,
    markdown: String,
    analysis: Option<ChapterAnalysis>,
}

#[derive(PartialEq, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterSummarySource {
    id: RecordId,
    number: u32,
    title: String,
    is_substantive: Option<bool>,
    summary: Option<String>,
}

impl Library {
    pub async fn open(root: &Path, dev: bool) -> Result<Self, String> {
        fs::create_dir_all(root).map_err(|error| format!("无法创建书库目录：{error}"))?;
        let (db, namespace, database) = if dev {
            const ENDPOINT: &str = "ws://localhost:8000";
            let db = any::connect(ENDPOINT)
                .await
                .map_err(|error| format!("无法连接开发数据库 {ENDPOINT}：{error}"))?;
            db.signin(Root {
                username: "root".into(),
                password: "root".into(),
            })
            .await
            .map_err(|error| format!("无法登录开发数据库 {ENDPOINT}：{error}"))?;
            (db, "main", "main")
        } else {
            let path = root.join("surrealdb");
            let path = path.to_string_lossy().replace('%', "%25");
            let db = any::connect(format!("surrealkv://{path}"))
                .await
                .map_err(database_error)?;
            (db, "sapere", "library")
        };
        db.use_ns(namespace)
            .use_db(database)
            .await
            .map_err(database_error)?;
        db.query(
            "DEFINE TABLE IF NOT EXISTS book;
             DEFINE TABLE IF NOT EXISTS chapter;
             DEFINE TABLE IF NOT EXISTS podcast;
             DEFINE INDEX IF NOT EXISTS chapter_book ON chapter FIELDS book_id;",
        )
        .await
        .and_then(|response| response.check())
        .map_err(database_error)?;
        Ok(Self {
            db,
            books: root.join("books"),
            access: Mutex::new(()),
            analysis_locks: Mutex::new(HashMap::new()),
            podcast_import: Mutex::new(()),
        })
    }

    pub async fn list(&self) -> Result<Vec<Book>, String> {
        let _access = self.access.lock().await;
        self.db
            .query("SELECT book_id, title, authors FROM book ORDER BY title, book_id;")
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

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
        let api_key = podcast_transcribe::gemini_api_key()?;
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
        let transcript = podcast_transcribe::transcribe_audio_file(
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

    pub async fn import<F>(
        &self,
        bytes: Vec<u8>,
        filename: String,
        planner: impl FnOnce(serde_json::Value) -> F,
    ) -> Result<BookPreview, String>
    where
        F: Future<Output = Result<ImportPlan, String>> + Send,
    {
        if bytes.is_empty() || bytes.len() > chapters::MAX_EPUB_BYTES {
            return Err("请选择不超过 64 MB 的 EPUB 文件。".into());
        }
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let book_lock = self.analysis_lock(&hash, None).await;
        let _import = book_lock.lock().await;
        {
            let _access = self.access.lock().await;
            if let Some(book) = self.find(&hash).await? {
                return self.preview(book).await;
            }
        }

        let (prepared, directory_data) = tokio::task::spawn_blocking(move || {
            let prepared = chapters::prepare(bytes, &filename)?;
            let directory_data = prepared.directory();
            Ok::<_, String>((prepared, directory_data))
        })
        .await
        .map_err(|error| format!("无法读取 EPUB 目录：{error}"))??;
        let plan = planner(directory_data).await.ok();

        let _access = self.access.lock().await;
        let directory = self.books.join(&hash);
        remove_directory(&directory)?;
        let output = directory.clone();
        let extracted = tokio::task::spawn_blocking(move || {
            chapters::extract(prepared, plan.as_ref(), &output)
        })
        .await
        .map_err(|error| format!("无法提取 EPUB 章节：{error}"))
        .and_then(|result| result);
        let extracted = match extracted {
            Ok(extracted) => extracted,
            Err(error) => return Err(cleanup_failed_import(&directory, error)),
        };
        let book = Book {
            book_id: hash,
            title: extracted.title,
            authors: extracted.authors,
            summary: None,
            text_characters: Some(extracted.text_characters),
            ai_chapter_plan: Some(extracted.ai_chapter_plan),
        };
        if let Err(error) = self
            .db
            .query(
                "BEGIN;
                 CREATE $record CONTENT $book RETURN NONE;
                 FOR $chapter IN $chapters {
                     CREATE chapter CONTENT {
                         book_id: $book_id,
                         number: $chapter.number,
                         title: $chapter.title,
                         markdown: $chapter.markdown
                     } RETURN NONE;
                 };
                 COMMIT;",
            )
            .bind(("record", RecordId::new("book", book.book_id.clone())))
            .bind(("book", book.clone()))
            .bind(("book_id", book.book_id.clone()))
            .bind(("chapters", extracted.chapters))
            .await
            .and_then(|response| response.check())
        {
            return Err(cleanup_failed_import(&directory, database_error(error)));
        }
        self.preview(book).await
    }

    pub async fn get(&self, book_id: &str) -> Result<BookPreview, String> {
        validate_id(book_id)?;
        let _access = self.access.lock().await;
        let book = self.find(book_id).await?.ok_or("书库中没有这本书。")?;
        self.preview(book).await
    }

    pub async fn analyze_chapter(
        &self,
        book_id: &str,
        number: u32,
    ) -> Result<ChapterAnalysis, String> {
        validate_id(book_id)?;
        let chapter_lock = self.analysis_lock(book_id, Some(number)).await;
        let _analysis = chapter_lock.lock().await;
        let (book, chapter) = {
            let _access = self.access.lock().await;
            let book = self.find(book_id).await?.ok_or("书库中没有这本书。")?;
            let chapters: Vec<ChapterForAnalysis> = self
                .db
                .query(
                    "SELECT id, title, markdown, extraction AS analysis FROM chapter
                     WHERE book_id = $book_id AND number = $number LIMIT 1;",
                )
                .bind(("book_id", book_id.to_owned()))
                .bind(("number", number))
                .await
                .and_then(|mut response| response.take(0))
                .map_err(database_error)?;
            let chapter = chapters.into_iter().next().ok_or("书库中没有这一章。")?;
            (book, chapter)
        };
        if let Some(analysis) = chapter.analysis {
            return Ok(analysis);
        }

        let analysis = chapter_analysis::analyze(
            &book.title,
            &book.authors,
            &chapter.title,
            &chapter.markdown,
        )
        .await?;
        self.save_chapter_analysis(chapter.id, analysis).await
    }

    pub async fn summarize_book(&self, book_id: &str) -> Result<String, String> {
        validate_id(book_id)?;
        let book_lock = self.analysis_lock(book_id, None).await;
        let _analysis = book_lock.lock().await;
        let (book, sources) = {
            let _access = self.access.lock().await;
            let book = self.find(book_id).await?.ok_or("书库中没有这本书。")?;
            if let Some(summary) = book.summary {
                return Ok(summary);
            }
            (book, self.summary_sources(book_id).await?)
        };
        if sources
            .iter()
            .any(|chapter| chapter.is_substantive.is_none())
        {
            return Err("请先完成所有章节的提炼。".into());
        }
        let chapters: Vec<_> = sources
            .iter()
            .filter_map(|chapter| {
                let summary = chapter.summary.as_deref()?.trim();
                (chapter.is_substantive == Some(true) && !summary.is_empty()).then_some(
                    ChapterSummary {
                        title: &chapter.title,
                        summary,
                    },
                )
            })
            .collect();
        if chapters.is_empty() {
            return Err("这本书没有可用于生成简介的章节摘要。".into());
        }

        let summary =
            chapter_analysis::summarize_book(&book.title, &book.authors, &chapters).await?;
        self.save_book_summary(book_id, &sources, summary).await
    }

    async fn analysis_lock(&self, book_id: &str, chapter_number: Option<u32>) -> Arc<Mutex<()>> {
        let mut locks = self.analysis_locks.lock().await;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let entry = locks
            .entry((book_id.to_owned(), chapter_number))
            .or_default();
        entry.upgrade().unwrap_or_else(|| {
            let lock = Arc::new(Mutex::new(()));
            *entry = Arc::downgrade(&lock);
            lock
        })
    }

    async fn summary_sources(&self, book_id: &str) -> Result<Vec<ChapterSummarySource>, String> {
        self.db
            .query(
                "SELECT id, number, title, extraction.is_substantive AS is_substantive,
                           extraction.summary AS summary
                    FROM chapter WHERE book_id = $book_id ORDER BY number;",
            )
            .bind(("book_id", book_id.to_owned()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    async fn save_book_summary(
        &self,
        book_id: &str,
        sources: &[ChapterSummarySource],
        summary: String,
    ) -> Result<String, String> {
        let _access = self.access.lock().await;
        if self.summary_sources(book_id).await? != sources {
            return Err("生成简介期间，书籍章节已发生变化。".into());
        }
        let updated: Vec<String> = self
            .db
            .query("UPDATE $record SET summary = $summary RETURN VALUE summary;")
            .bind(("record", RecordId::new("book", book_id.to_owned())))
            .bind(("summary", summary))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        updated
            .into_iter()
            .next()
            .ok_or_else(|| "这本书已从书库删除。".into())
    }

    async fn save_chapter_analysis(
        &self,
        record: RecordId,
        analysis: ChapterAnalysis,
    ) -> Result<ChapterAnalysis, String> {
        let _access = self.access.lock().await;
        // Writing to the selected record keeps a deletion or reimport from restoring old data.
        let updated: Vec<ChapterAnalysis> = self
            .db
            .query("UPDATE $record SET extraction = $analysis RETURN VALUE extraction;")
            .bind(("record", record))
            .bind(("analysis", analysis))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        updated
            .into_iter()
            .next()
            .ok_or_else(|| "该章节已从书库删除。".into())
    }

    pub async fn delete(&self, book_id: &str) -> Result<(), String> {
        validate_id(book_id)?;
        let _access = self.access.lock().await;
        self.db
            .query(
                "BEGIN;
                 DELETE chapter WHERE book_id = $book_id RETURN NONE;
                 DELETE $record RETURN NONE;
                 COMMIT;",
            )
            .bind(("book_id", book_id.to_owned()))
            .bind(("record", RecordId::new("book", book_id.to_owned())))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        remove_directory(&self.books.join(book_id))
    }

    pub async fn shutdown(&self) -> Result<(), String> {
        let _access = self.access.lock().await;
        self.db.shutdown().await.map_err(database_error)
    }

    async fn find(&self, book_id: &str) -> Result<Option<Book>, String> {
        self.db
            .select(RecordId::new("book", book_id.to_owned()))
            .await
            .map_err(database_error)
    }

    async fn preview(&self, book: Book) -> Result<BookPreview, String> {
        let chapters: Vec<Chapter> = self.db
            .query("SELECT number, title, markdown, extraction AS analysis FROM chapter WHERE book_id = $book_id ORDER BY number;")
            .bind(("book_id", book.book_id.clone()))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        Ok(BookPreview {
            directory: self.books.join(&book.book_id),
            book,
            chapters,
        })
    }
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.len() == 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Ok(());
    }
    Err("无效的书籍 ID。".into())
}

fn remove_directory(directory: &Path) -> Result<(), String> {
    match fs::remove_dir_all(directory) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("无法清理书籍图片目录：{error}")),
    }
}

fn cleanup_failed_import(directory: &Path, error: String) -> String {
    match remove_directory(directory) {
        Ok(()) => error,
        Err(cleanup) => format!("{error}\n{cleanup}"),
    }
}

fn database_error(error: surrealdb::Error) -> String {
    format!("书库数据库操作失败：{error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::toc_fixture;

    async fn offline(_: serde_json::Value) -> Result<ImportPlan, String> {
        Err("offline".into())
    }

    #[test]
    fn deduplicates_persists_and_deletes_only_the_selected_book() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path(), false).await.unwrap();
                let bytes = toc_fixture(false);
                let expected_id = format!("{:x}", Sha256::digest(&bytes));
                let first = library
                    .import(bytes.clone(), "first.epub".into(), |_| async {
                        Ok(ImportPlan {
                            chapter_ids: vec![1, 3],
                        })
                    })
                    .await
                    .unwrap();
                let duplicate = library
                    .import(bytes, "renamed.epub".into(), offline)
                    .await
                    .unwrap();
                assert_eq!(first.book.book_id, expected_id);
                assert_eq!(first.book.book_id, duplicate.book.book_id);
                assert_eq!(duplicate.book.text_characters, Some(33));
                assert_eq!(duplicate.book.ai_chapter_plan, Some(true));
                assert_eq!(library.list().await.unwrap().len(), 1);
                assert!(first.directory.join("assets/1.svg").is_file());
                assert!(
                    first
                        .chapters
                        .iter()
                        .all(|chapter| chapter.analysis.is_none())
                );

                assert!(first.book.summary.is_none());
                assert_eq!(
                    library.summarize_book(&expected_id).await.unwrap_err(),
                    "请先完成所有章节的提炼。"
                );

                let ids: Vec<RecordId> = library
                    .db
                    .query("SELECT VALUE id FROM chapter WHERE book_id = $book_id ORDER BY number;")
                    .bind(("book_id", expected_id.clone()))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                for (id, is_substantive, points, summary) in [
                    (
                        ids[0].clone(),
                        true,
                        vec!["练完后马上核对结果。".into()],
                        "本章讨论练习和反馈之间的关系。",
                    ),
                    (ids[1].clone(), false, vec![], ""),
                ] {
                    library
                        .save_chapter_analysis(
                            id,
                            ChapterAnalysis {
                                is_substantive,
                                points,
                                summary: summary.into(),
                            },
                        )
                        .await
                        .unwrap();
                }

                let sources = library.summary_sources(&expected_id).await.unwrap();
                assert_eq!(sources[0].id, ids[0]);
                assert_eq!(sources[0].is_substantive, Some(true));
                assert_eq!(sources[1].id, ids[1]);
                assert_eq!(sources[1].is_substantive, Some(false));
                let summary = "全书讲的是如何通过练习和反馈学习。";
                library
                    .save_book_summary(&expected_id, &sources, summary.into())
                    .await
                    .unwrap();

                let other = library
                    .import(toc_fixture(true), "other.epub".into(), offline)
                    .await
                    .unwrap();
                let other_id = other.book.book_id;
                assert_ne!(other_id, expected_id);
                library.shutdown().await.unwrap();
                drop(library);

                let library = Library::open(directory.path(), false).await.unwrap();
                let reopened = library.get(&expected_id).await.unwrap();
                assert_eq!(reopened.book.summary.as_deref(), Some(summary));
                assert_eq!(library.summarize_book(&expected_id).await.unwrap(), summary);
                assert_eq!(reopened.chapters.len(), 2);
                assert!(reopened.chapters[0].markdown.contains("assets/1.svg"));
                assert!(reopened.directory.join("assets/1.svg").is_file());
                let analysis = library.analyze_chapter(&expected_id, 1).await.unwrap();
                assert!(analysis.is_substantive);
                assert_eq!(analysis.points, ["练完后马上核对结果。"]);
                assert_eq!(analysis.summary, "本章讨论练习和反馈之间的关系。");
                assert_eq!(
                    reopened.chapters[0].analysis.as_ref().unwrap().summary,
                    analysis.summary
                );
                let non_body = reopened.chapters[1].analysis.as_ref().unwrap();
                assert!(!non_body.is_substantive);
                assert!(non_body.points.is_empty());
                assert!(non_body.summary.is_empty());

                library.delete(&expected_id).await.unwrap();
                assert!(library.get(&expected_id).await.is_err());
                assert!(
                    library
                        .save_book_summary(&expected_id, &sources, summary.into())
                        .await
                        .is_err()
                );
                assert!(!first.directory.exists());
                assert!(
                    library
                        .save_chapter_analysis(ids[0].clone(), analysis)
                        .await
                        .is_err()
                );
                let remaining: Vec<String> = library
                    .db
                    .query("SELECT VALUE book_id FROM chapter;")
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                assert_eq!(remaining, [other_id.clone(), other_id.clone()]);
                assert_eq!(library.list().await.unwrap()[0].book_id, other_id);
                assert!(other.directory.join("assets/1.svg").is_file());
                library.delete(&expected_id).await.unwrap();
                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

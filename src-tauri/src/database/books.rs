use std::{
    fs,
    future::Future,
    io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use surrealdb::types::{RecordId, SurrealValue};

use crate::epub::{
    analysis::{self, ChapterAnalysis, ChapterSummary, ImportPlan},
    chapters::{self, Chapter},
};

use super::{
    Library, PointRetention, database_error,
    points::DETACH_POINT_SOURCES,
    topics::{TOPIC_GUARD, TOPIC_WRITE},
    write_transaction,
};

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub struct Book {
    pub(super) book_id: String,
    pub(super) title: String,
    pub(super) authors: Vec<String>,
    cover: Option<String>,
    summary: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct BookListItem {
    pub book_id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub cover_path: Option<PathBuf>,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct BookListRow {
    book_id: String,
    title: String,
    authors: Vec<String>,
    cover: Option<String>,
}

#[derive(Serialize)]
pub struct BookPreview {
    #[serde(flatten)]
    pub(super) book: Book,
    directory: PathBuf,
    pub(super) chapters: Vec<Chapter>,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterRow {
    id: RecordId,
    title: String,
    number: u32,
    markdown: String,
    summary: Option<String>,
    points: Vec<String>,
}

impl ChapterRow {
    fn take_chapter_analysis(&mut self) -> Option<ChapterAnalysis> {
        Some(ChapterAnalysis {
            summary: self.summary.take()?,
            points: std::mem::take(&mut self.points),
        })
    }
}

#[derive(PartialEq, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterSummarySource {
    id: RecordId,
    number: u32,
    title: String,
    summary: Option<String>,
}

impl Library {
    pub async fn list(&self) -> Result<Vec<BookListItem>, String> {
        let _access = self.access.lock().await;
        let rows: Vec<BookListRow> = self
            .db
            .query("SELECT <string> record::id(id) AS book_id, title, authors, cover FROM book ORDER BY title, book_id;")
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let cover_path = row
                    .cover
                    .map(|file| self.books.join(&row.book_id).join(file))
                    .filter(|path| path.is_file());
                BookListItem {
                    book_id: row.book_id,
                    title: row.title,
                    authors: row.authors,
                    cover_path,
                }
            })
            .collect())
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
            cover: extracted.cover,
            summary: None,
        };
        if let Err(error) = self
            .db
            .query(
                "BEGIN;
                 CREATE $record SET title = $book.title, authors = $book.authors,
                     cover = $book.cover, summary = $book.summary RETURN NONE;
                 FOR $chapter IN $chapters {
                     CREATE chapter CONTENT {
                         book: $record,
                         number: $chapter.number,
                         title: $chapter.title,
                         markdown: $chapter.markdown
                     } RETURN NONE;
                 };
                 COMMIT;",
            )
            .bind(("record", RecordId::new("book", book.book_id.clone())))
            .bind(("book", book.clone()))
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
        let (book, mut chapter) = {
            let _access = self.access.lock().await;
            let book = self.find(book_id).await?.ok_or("书库中没有这本书。")?;
            let chapter = self
                .chapters(RecordId::new("book", book_id.to_owned()), Some(number))
                .await?
                .into_iter()
                .next()
                .ok_or("书库中没有这一章。")?;
            (book, chapter)
        };
        if let Some(analysis) = chapter.take_chapter_analysis() {
            return Ok(analysis);
        }

        let api_key = self.resolve_gemini_api_key().await?;
        let analysis = analysis::analyze(
            api_key.clone(),
            &book.title,
            &book.authors,
            &chapter.title,
            &chapter.markdown,
        )
        .await?;
        self.save_source_analysis(
            chapter.id,
            analysis.summary.clone(),
            &analysis.points,
            Some(api_key),
        )
        .await?;
        Ok(analysis)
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
        let chapters = sources
            .iter()
            .map(|chapter| {
                Some(ChapterSummary {
                    title: &chapter.title,
                    summary: chapter.summary.as_deref()?,
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("请先完成所有章节的提炼。")?;
        if chapters.is_empty() {
            return Err("这本书没有可用于生成简介的章节摘要。".into());
        }

        let api_key = self.resolve_gemini_api_key().await?;
        let summary =
            analysis::summarize_book(api_key, &book.title, &book.authors, &chapters).await?;
        self.save_book_summary(book_id, &sources, summary).await
    }

    pub(crate) async fn delete(
        &self,
        book_id: &str,
        point_retention: PointRetention,
    ) -> Result<(), String> {
        validate_id(book_id)?;
        let _access = self.access.lock().await;
        let delete_points = point_retention.delete_statement();
        let mutation = self
            .source_topic_deletion(
                "SELECT VALUE id FROM chapter WHERE book = $source_record",
                RecordId::new("book", book_id.to_owned()),
                point_retention,
            )
            .await?;
        write_transaction(|| {
            self.db
                .query(format!(
                    "BEGIN; {TOPIC_GUARD}
                 LET $sources = SELECT VALUE id FROM chapter WHERE book = $book;
                 {delete_points}
                 {DETACH_POINT_SOURCES}
                 DELETE chapter WHERE book = $book RETURN NONE;
                 DELETE $book RETURN NONE;
                 {TOPIC_WRITE} COMMIT;"
                ))
                .bind(("topic_revision", mutation.revision))
                .bind(("topic_updates", mutation.updates()))
                .bind(("topic_changed", mutation.dirty))
                .bind(("book", RecordId::new("book", book_id.to_owned())))
        })
        .await?;
        remove_directory(&self.books.join(book_id))
    }

    async fn summary_sources(&self, book_id: &str) -> Result<Vec<ChapterSummarySource>, String> {
        self.db
            .query(
                "SELECT id, number, title, summary
                 FROM chapter WHERE book = $book ORDER BY number;",
            )
            .bind(("book", RecordId::new("book", book_id.to_owned())))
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

    pub(super) async fn find(&self, book_id: &str) -> Result<Option<Book>, String> {
        self.db
            .query("SELECT <string> record::id(id) AS book_id, title, authors, cover, summary FROM ONLY $book;")
            .bind(("book", RecordId::new("book", book_id.to_owned())))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    async fn chapters(
        &self,
        book: RecordId,
        number: Option<u32>,
    ) -> Result<Vec<ChapterRow>, String> {
        self.db
            .query(
                "SELECT id, title, number, markdown, summary,
                    (SELECT VALUE content FROM point WHERE source = $parent.id ORDER BY position) AS points
                 FROM chapter WHERE book = $book AND ($number = NONE OR number = $number)
                 ORDER BY number;",
            )
            .bind(("book", book))
            .bind(("number", number))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    async fn preview(&self, book: Book) -> Result<BookPreview, String> {
        let chapters = self
            .chapters(RecordId::new("book", book.book_id.clone()), None)
            .await?
            .into_iter()
            .map(|mut chapter| {
                let analysis = chapter.take_chapter_analysis();
                Chapter {
                    number: chapter.number,
                    title: chapter.title,
                    markdown: chapter.markdown,
                    analysis,
                }
            })
            .collect();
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
                    .query("SELECT VALUE id FROM chapter WHERE book = $book ORDER BY number;")
                    .bind(("book", RecordId::new("book", expected_id.clone())))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                for (id, points, summary) in [
                    (
                        ids[0].clone(),
                        vec!["练完后马上核对结果。".into()],
                        "本章讨论练习和反馈之间的关系。",
                    ),
                    (ids[1].clone(), vec![], "本章介绍练习的背景。"),
                ] {
                    library
                        .save_source_analysis(id, summary.into(), &points, None)
                        .await
                        .unwrap();
                }

                let sources = library.summary_sources(&expected_id).await.unwrap();
                assert_eq!(sources[0].id, ids[0]);
                assert_eq!(
                    sources[0].summary.as_deref(),
                    Some("本章讨论练习和反馈之间的关系。")
                );
                assert_eq!(sources[1].id, ids[1]);
                assert_eq!(sources[1].summary.as_deref(), Some("本章介绍练习的背景。"));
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
                assert_eq!(analysis.points, ["练完后马上核对结果。"]);
                assert_eq!(analysis.summary, "本章讨论练习和反馈之间的关系。");
                assert_eq!(
                    reopened.chapters[0].analysis.as_ref().unwrap().summary,
                    analysis.summary
                );
                let without_points = library.analyze_chapter(&expected_id, 2).await.unwrap();
                assert!(without_points.points.is_empty());
                assert_eq!(without_points.summary, "本章介绍练习的背景。");

                library.delete(&expected_id, PointRetention::KeepAll).await.unwrap();
                assert!(library.get(&expected_id).await.is_err());
                let retained = library.list_points().await.unwrap();
                assert_eq!(retained.len(), 1);
                assert_eq!(retained[0].status, "inbox");
                assert!(retained[0].source_deleted);
                assert!(
                    library
                        .save_book_summary(&expected_id, &sources, summary.into())
                        .await
                        .is_err()
                );
                assert!(!first.directory.exists());
                assert!(
                    library
                        .save_source_analysis(
                            ids[0].clone(),
                            analysis.summary,
                            &analysis.points,
                            None
                        )
                        .await
                        .is_err()
                );
                let remaining: Vec<RecordId> = library
                    .db
                    .query("SELECT VALUE book FROM chapter;")
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                assert_eq!(remaining, vec![RecordId::new("book", other_id.clone()); 2]);
                assert_eq!(library.list().await.unwrap()[0].book_id, other_id);
                assert!(other.directory.join("assets/1.svg").is_file());
                library
                    .import(toc_fixture(false), "reimported.epub".into(), offline)
                    .await
                    .unwrap();
                let chapter: Option<RecordId> = library
                    .db
                    .query("SELECT VALUE id FROM ONLY chapter WHERE book = $book AND number = 1 LIMIT 1;")
                    .bind(("book", RecordId::new("book", expected_id.clone())))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                library
                    .save_source_analysis(
                        chapter.unwrap(),
                        "重新提炼的摘要。".into(),
                        &["重新提炼的要点。".into(), "另一条新要点。".into()],
                        None,
                    )
                    .await
                    .unwrap();
                let new_point = library
                    .list_points()
                    .await
                    .unwrap()
                    .into_iter()
                    .find(|point| !point.source_deleted)
                    .unwrap();
                library.update_point_status(&new_point.point_id, "useful").await.unwrap();
                library.delete(&expected_id, PointRetention::DeleteAll).await.unwrap();
                assert_eq!(library.list_points().await.unwrap(), retained);
                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

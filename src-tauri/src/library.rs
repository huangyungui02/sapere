use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use surrealdb::{
    Surreal,
    engine::local::{Db, SurrealKv},
    types::{RecordId, SurrealValue},
};
use tauri::async_runtime::Mutex;

use crate::{
    chapter_analysis::{self, ChapterAnalysis},
    chapters::{self, Chapter},
};

pub struct Library {
    db: Surreal<Db>,
    books: PathBuf,
    access: Mutex<()>,
    chapter_locks: Mutex<HashMap<(String, u32), Weak<Mutex<()>>>>,
}

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub struct Book {
    book_id: String,
    title: String,
    authors: Vec<String>,
}

#[derive(Serialize)]
pub struct BookPreview {
    #[serde(flatten)]
    book: Book,
    directory: PathBuf,
    chapters: Vec<Chapter>,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterForAnalysis {
    id: RecordId,
    title: String,
    markdown: String,
    analysis: Option<ChapterAnalysis>,
}

impl Library {
    pub async fn open(root: &Path) -> Result<Self, String> {
        fs::create_dir_all(root).map_err(|error| format!("无法创建书库目录：{error}"))?;
        let db = Surreal::new::<SurrealKv>(root.join("surrealdb"))
            .await
            .map_err(database_error)?;
        db.use_ns("sapere")
            .use_db("library")
            .await
            .map_err(database_error)?;
        db.query(
            "DEFINE TABLE IF NOT EXISTS book;
             DEFINE TABLE IF NOT EXISTS chapter;
             DEFINE INDEX IF NOT EXISTS chapter_book ON chapter FIELDS book_id;",
        )
        .await
        .and_then(|response| response.check())
        .map_err(database_error)?;
        Ok(Self {
            db,
            books: root.join("books"),
            access: Mutex::new(()),
            chapter_locks: Mutex::new(HashMap::new()),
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

    pub async fn import(&self, bytes: Vec<u8>, filename: String) -> Result<BookPreview, String> {
        if bytes.is_empty() || bytes.len() > chapters::MAX_EPUB_BYTES {
            return Err("请选择不超过 64 MB 的 EPUB 文件。".into());
        }
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let _access = self.access.lock().await;
        if let Some(book) = self.find(&hash).await? {
            return self.preview(book).await;
        }

        let directory = self.books.join(&hash);
        remove_directory(&directory)?;
        let output = directory.clone();
        let extracted =
            tokio::task::spawn_blocking(move || chapters::extract(&bytes, &filename, &output))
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
        let chapter_lock = {
            let mut locks = self.chapter_locks.lock().await;
            locks.retain(|_, lock| lock.strong_count() > 0);
            let entry = locks.entry((book_id.to_owned(), number)).or_default();
            entry.upgrade().unwrap_or_else(|| {
                let lock = Arc::new(Mutex::new(()));
                *entry = Arc::downgrade(&lock);
                lock
            })
        };
        let _analysis = chapter_lock.lock().await;
        let chapter = {
            let _access = self.access.lock().await;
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
            chapters.into_iter().next().ok_or("书库中没有这一章。")?
        };
        if let Some(analysis) = chapter.analysis {
            return Ok(analysis);
        }

        let analysis = chapter_analysis::analyze(&chapter.title, &chapter.markdown).await?;
        self.save_chapter_analysis(chapter.id, analysis).await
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

    #[test]
    fn deduplicates_persists_and_deletes_only_the_selected_book() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path()).await.unwrap();
                let bytes = toc_fixture(false);
                let expected_id = format!("{:x}", Sha256::digest(&bytes));
                let first = library
                    .import(bytes.clone(), "first.epub".into())
                    .await
                    .unwrap();
                let duplicate = library.import(bytes, "renamed.epub".into()).await.unwrap();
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

                let other = library
                    .import(toc_fixture(true), "other.epub".into())
                    .await
                    .unwrap();
                let other_id = other.book.book_id;
                assert_ne!(other_id, expected_id);
                library.shutdown().await.unwrap();
                drop(library);

                let library = Library::open(directory.path()).await.unwrap();
                let reopened = library.get(&expected_id).await.unwrap();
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

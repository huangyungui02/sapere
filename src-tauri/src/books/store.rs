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
use surrealdb::types::{RecordId, SurrealValue};
use tauri::async_runtime::Mutex;

use crate::{
    db::{Database, database_error, write_transaction},
    points::{DETACH_POINT_SOURCES, PointRetention},
    topics::{self, TOPIC_GUARD, TOPIC_WRITE},
};

use super::{
    analysis::ImportPlan,
    chapters::{self, Chapter},
};

#[derive(Default)]
pub(crate) struct BooksState {
    import_locks: Mutex<HashMap<String, Weak<Mutex<()>>>>,
}

impl BooksState {
    async fn import_lock(&self, book_id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.import_locks.lock().await;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let entry = locks.entry(book_id.to_owned()).or_default();
        entry.upgrade().unwrap_or_else(|| {
            let lock = Arc::new(Mutex::new(()));
            *entry = Arc::downgrade(&lock);
            lock
        })
    }
}

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct Book {
    pub(crate) book_id: String,
    pub(crate) title: String,
    pub(crate) authors: Vec<String>,
    cover: Option<String>,
}

#[derive(Clone, Serialize)]
pub(crate) struct BookListItem {
    pub(crate) book_id: String,
    pub(crate) title: String,
    pub(crate) authors: Vec<String>,
    pub(crate) cover_path: Option<PathBuf>,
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
pub(crate) struct BookPreview {
    #[serde(flatten)]
    pub(crate) book: Book,
    directory: PathBuf,
    pub(crate) chapters: Vec<Chapter>,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChapterRow {
    title: String,
    number: u32,
    markdown: String,
    summary: Option<String>,
}

pub(crate) async fn list(db: &Database) -> Result<Vec<BookListItem>, String> {
    let _access = db.access.lock().await;
    let rows: Vec<BookListRow> = db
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
                .map(|file| db.books_dir.join(&row.book_id).join(file))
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

pub(crate) async fn import<F>(
    db: &Database,
    state: &BooksState,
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
    let book_lock = state.import_lock(&hash).await;
    let _import = book_lock.lock().await;
    {
        let _access = db.access.lock().await;
        if let Some(book) = find(db, &hash).await? {
            return preview(db, book).await;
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

    let _access = db.access.lock().await;
    let directory = db.books_dir.join(&hash);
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
    };
    if let Err(error) = db
        .db
        .query(
            "BEGIN;
                 CREATE $record SET title = $book.title, authors = $book.authors,
                     cover = $book.cover RETURN NONE;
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
    preview(db, book).await
}

pub(crate) async fn get(db: &Database, book_id: &str) -> Result<BookPreview, String> {
    validate_id(book_id)?;
    let _access = db.access.lock().await;
    let book = find(db, book_id).await?.ok_or("书库中没有这本书。")?;
    preview(db, book).await
}

pub(crate) async fn delete(
    db: &Database,
    book_id: &str,
    point_retention: PointRetention,
) -> Result<(), String> {
    let _vectors = db.vector_guard()?;
    validate_id(book_id)?;
    let _access = db.access.lock().await;
    let delete_points = point_retention.delete_statement();
    let mutation = topics::source_topic_deletion(
        db,
        "SELECT VALUE id FROM chapter WHERE book = $source_record",
        RecordId::new("book", book_id.to_owned()),
        point_retention,
    )
    .await?;
    write_transaction(|| {
        db.db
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
    remove_directory(&db.books_dir.join(book_id))
}

pub(crate) async fn find(db: &Database, book_id: &str) -> Result<Option<Book>, String> {
    db.db
        .query("SELECT <string> record::id(id) AS book_id, title, authors, cover FROM ONLY $book;")
        .bind(("book", RecordId::new("book", book_id.to_owned())))
        .await
        .and_then(|mut response| response.take(0))
        .map_err(database_error)
}

async fn chapters(db: &Database, book: RecordId) -> Result<Vec<ChapterRow>, String> {
    db.db
        .query(
            "SELECT title, number, markdown, summary
                 FROM chapter WHERE book = $book
                 ORDER BY number;",
        )
        .bind(("book", book))
        .await
        .and_then(|mut response| response.take(0))
        .map_err(database_error)
}

async fn preview(db: &Database, book: Book) -> Result<BookPreview, String> {
    let chapters = chapters(db, RecordId::new("book", book.book_id.clone()))
        .await?
        .into_iter()
        .map(|chapter| Chapter {
            number: chapter.number,
            title: chapter.title,
            markdown: chapter.markdown,
            summary: chapter.summary,
        })
        .collect();
    Ok(BookPreview {
        directory: db.books_dir.join(&book.book_id),
        book,
        chapters,
    })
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
    use crate::{content, points, tests::toc_fixture};

    async fn offline(_: serde_json::Value) -> Result<ImportPlan, String> {
        Err("offline".into())
    }

    #[test]
    fn deduplicates_persists_and_deletes_only_the_selected_book() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let db = Database::open(directory.path(), false).await.unwrap();
                let state = BooksState::default();
                let bytes = toc_fixture(false);
                let expected_id = format!("{:x}", Sha256::digest(&bytes));
                let first = import(&db, &state, bytes.clone(), "first.epub".into(), |_| async {
                    Ok(ImportPlan {
                        chapter_ids: vec![1, 3],
                    })
                })
                .await
                .unwrap();
                let duplicate = import(&db, &state, bytes, "renamed.epub".into(), offline)
                    .await
                    .unwrap();
                assert_eq!(first.book.book_id, expected_id);
                assert_eq!(first.book.book_id, duplicate.book.book_id);
                assert_eq!(list(&db).await.unwrap().len(), 1);
                assert!(first.directory.join("assets/1.svg").is_file());
                assert!(
                    first
                        .chapters
                        .iter()
                        .all(|chapter| chapter.summary.is_none())
                );

                let ids: Vec<RecordId> = db
                    .db
                    .query("SELECT VALUE id FROM chapter WHERE book = $book ORDER BY number;")
                    .bind(("book", RecordId::new("book", expected_id.clone())))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                assert!(points::list_points(&db).await.unwrap().is_empty());
                for (id, point_list, summary) in [
                    (
                        ids[0].clone(),
                        vec!["练完后马上核对结果。".into()],
                        "本章讨论练习和反馈之间的关系。",
                    ),
                    (ids[1].clone(), vec![], "本章介绍练习的背景。"),
                ] {
                    points::append_source_points(&db, id.clone(), &point_list, None)
                        .await
                        .unwrap();
                    content::save_source_summary(&db, id, summary).await.unwrap();
                }

                let other = import(&db, &state, toc_fixture(true), "other.epub".into(), offline)
                    .await
                    .unwrap();
                let other_id = other.book.book_id;
                assert_ne!(other_id, expected_id);
                db.shutdown().await.unwrap();
                drop(db);

                let db = Database::open(directory.path(), false).await.unwrap();
                let reopened = get(&db, &expected_id).await.unwrap();
                assert_eq!(reopened.chapters.len(), 2);
                assert!(reopened.chapters[0].markdown.contains("assets/1.svg"));
                assert!(reopened.directory.join("assets/1.svg").is_file());
                assert_eq!(
                    reopened.chapters[0].summary.as_deref(),
                    Some("本章讨论练习和反馈之间的关系。")
                );
                assert_eq!(
                    reopened.chapters[1].summary.as_deref(),
                    Some("本章介绍练习的背景。")
                );
                assert_eq!(
                    points::list_points(&db).await.unwrap()[0].content,
                    "练完后马上核对结果。"
                );

                delete(&db, &expected_id, PointRetention::KeepAll)
                    .await
                    .unwrap();
                assert!(get(&db, &expected_id).await.is_err());
                let retained = points::list_points(&db).await.unwrap();
                assert_eq!(retained.len(), 1);
                assert_eq!(retained[0].status, "pending");
                assert!(retained[0].source_deleted);
                assert!(
                    content::save_source_summary(&db, ids[0].clone(), "已经删除")
                        .await
                        .is_err()
                );
                assert!(!first.directory.exists());
                assert!(
                    points::append_source_points(&db, ids[0].clone(), &["已经删除".into()], None)
                        .await
                        .is_err()
                );
                let remaining: Vec<RecordId> = db
                    .db
                    .query("SELECT VALUE book FROM chapter;")
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                assert_eq!(remaining, vec![RecordId::new("book", other_id.clone()); 2]);
                assert_eq!(list(&db).await.unwrap()[0].book_id, other_id);
                assert!(other.directory.join("assets/1.svg").is_file());
                import(
                    &db,
                    &state,
                    toc_fixture(false),
                    "reimported.epub".into(),
                    offline,
                )
                .await
                .unwrap();
                let chapter: Option<RecordId> = db
                    .db
                    .query("SELECT VALUE id FROM ONLY chapter WHERE book = $book AND number = 1 LIMIT 1;")
                    .bind(("book", RecordId::new("book", expected_id.clone())))
                    .await
                    .unwrap()
                    .take(0)
                    .unwrap();
                points::append_source_points(
                    &db,
                    chapter.unwrap(),
                    &["重新提炼的要点。".into(), "另一条新要点。".into()],
                    None,
                )
                .await
                .unwrap();
                let new_point = points::list_points(&db)
                    .await
                    .unwrap()
                    .into_iter()
                    .find(|point| !point.source_deleted)
                    .unwrap();
                points::update_point_status(&db, &new_point.point_id, "curated")
                    .await
                    .unwrap();
                delete(&db, &expected_id, PointRetention::DeleteAll)
                    .await
                    .unwrap();
                assert_eq!(points::list_points(&db).await.unwrap(), retained);
                db.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

mod books;
mod content_chat;
mod migrations;
mod podcasts;
mod points;
mod settings;
mod thoughts;
mod topics;
mod youtube;

use std::{
    collections::HashMap,
    fs,
    future::IntoFuture,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::Duration,
};

use surrealdb::{
    IndexedResults, Surreal,
    engine::any::{self, Any},
    opt::auth::Root,
    types::{QueryError, RecordId},
};
use tauri::async_runtime::Mutex;

pub use books::{BookListItem, BookPreview};
pub(crate) use content_chat::ContentChatSource;
pub(crate) use podcasts::{PodcastEpisode, PodcastMetadata};
pub(crate) use points::{
    MergedPointDeletion, Point, PointChanges, PointChatDelta, PointMessage, PointRetention,
    PointSource, SimilarPoint,
};
pub(crate) use settings::SettingsView;
pub(crate) use thoughts::{Thought, ThoughtChatEvent};
pub(crate) use topics::{ClassificationResult, Topic};

pub struct Library {
    pub(super) db: Surreal<Any>,
    pub(super) books: PathBuf,
    pub(super) access: Mutex<()>,
    pub(super) analysis_locks: Mutex<HashMap<(String, Option<u32>), Weak<Mutex<()>>>>,
    pub(super) chat_locks: Mutex<HashMap<RecordId, Weak<Mutex<()>>>>,
    pub(super) podcast_import: Mutex<()>,
    youtube_import: Mutex<()>,
    classification: Mutex<()>,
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
        migrations::run(&db).await?;
        Ok(Self {
            db,
            books: root.join("books"),
            access: Mutex::new(()),
            analysis_locks: Mutex::new(HashMap::new()),
            chat_locks: Mutex::new(HashMap::new()),
            podcast_import: Mutex::new(()),
            youtube_import: Mutex::new(()),
            classification: Mutex::new(()),
        })
    }

    pub async fn shutdown(&self) -> Result<(), String> {
        let _access = self.access.lock().await;
        self.db.shutdown().await.map_err(database_error)
    }

    pub(super) async fn analysis_lock(
        &self,
        book_id: &str,
        chapter_number: Option<u32>,
    ) -> Arc<Mutex<()>> {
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

    pub(super) async fn chat_lock(&self, record: RecordId) -> Arc<Mutex<()>> {
        let mut locks = self.chat_locks.lock().await;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let entry = locks.entry(record).or_default();
        entry.upgrade().unwrap_or_else(|| {
            let lock = Arc::new(Mutex::new(()));
            *entry = Arc::downgrade(&lock);
            lock
        })
    }
}

async fn write_transaction<F>(query: impl Fn() -> F) -> Result<(), String>
where
    F: IntoFuture<Output = Result<IndexedResults, surrealdb::Error>>,
{
    let mut retry_delays = [10, 30, 90].into_iter();
    loop {
        let mut response = query().await.map_err(database_error)?;
        let errors = response.take_errors();
        let error = errors
            .iter()
            .filter(|(_, error)| error.query_details() != Some(&QueryError::NotExecuted))
            .min_by_key(|(index, _)| *index)
            .or_else(|| errors.iter().min_by_key(|(index, _)| *index));
        let Some((_, error)) = error else {
            return Ok(());
        };
        if error.query_details() == Some(&QueryError::TransactionConflict)
            && let Some(delay) = retry_delays.next()
        {
            tokio::time::sleep(Duration::from_millis(delay)).await;
        } else {
            return Err(database_error(error.clone()));
        }
    }
}

pub(super) fn database_error(error: surrealdb::Error) -> String {
    format!("书库数据库操作失败：{error}")
}

mod books;
mod content;
mod podcasts;
mod points;
mod settings;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

use surrealdb::{
    Surreal,
    engine::any::{self, Any},
    opt::auth::Root,
};
use tauri::async_runtime::Mutex;

pub use books::{BookListItem, BookPreview};
pub(crate) use podcasts::{PodcastEpisode, PodcastMetadata};
pub(crate) use points::{Point, PointChatDelta, PointSource};
pub(crate) use settings::SettingsView;

pub struct Library {
    pub(super) db: Surreal<Any>,
    pub(super) books: PathBuf,
    pub(super) access: Mutex<()>,
    pub(super) analysis_locks: Mutex<HashMap<(String, Option<u32>), Weak<Mutex<()>>>>,
    pub(super) point_chat_locks: Mutex<HashMap<String, Weak<Mutex<()>>>>,
    pub(super) podcast_import: Mutex<()>,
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
             DEFINE TABLE IF NOT EXISTS content;
             DEFINE TABLE IF NOT EXISTS podcast;
             DEFINE TABLE IF NOT EXISTS episode;
             DEFINE TABLE IF NOT EXISTS point;
             DEFINE TABLE IF NOT EXISTS setting;
             DEFINE FIELD OVERWRITE source ON content TYPE record<book | episode>;
             DEFINE FIELD IF NOT EXISTS podcast ON episode TYPE record<podcast>;
             DEFINE FIELD IF NOT EXISTS content_id ON point TYPE record<content>;
             DEFINE INDEX IF NOT EXISTS content_source_number ON content FIELDS source, number UNIQUE;
             DEFINE INDEX IF NOT EXISTS episode_podcast ON episode FIELDS podcast;
             DEFINE INDEX IF NOT EXISTS point_content_position ON point FIELDS content_id, position UNIQUE;
             DEFINE INDEX IF NOT EXISTS point_status ON point FIELDS status;",
        )
        .await
        .and_then(|response| response.check())
        .map_err(database_error)?;
        Ok(Self {
            db,
            books: root.join("books"),
            access: Mutex::new(()),
            analysis_locks: Mutex::new(HashMap::new()),
            point_chat_locks: Mutex::new(HashMap::new()),
            podcast_import: Mutex::new(()),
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

    pub(super) async fn point_chat_lock(&self, point_id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.point_chat_locks.lock().await;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let entry = locks.entry(point_id.to_owned()).or_default();
        entry.upgrade().unwrap_or_else(|| {
            let lock = Arc::new(Mutex::new(()));
            *entry = Arc::downgrade(&lock);
            lock
        })
    }
}

pub(super) fn database_error(error: surrealdb::Error) -> String {
    format!("书库数据库操作失败：{error}")
}

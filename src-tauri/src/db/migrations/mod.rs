use surrealdb::{Surreal, engine::any::Any};

use super::{database_error, write_transaction};

// Released scripts are immutable. Append a new migration for each schema change.
// The baseline retains the schema version already used by development libraries.
const MIGRATIONS: &[(i64, &str)] = &[
    (4, include_str!("004_baseline.surql")),
    (5, include_str!("005_simplify_fields.surql")),
    (6, include_str!("006_thoughts.surql")),
    (7, include_str!("007_topics.surql")),
    (8, include_str!("008_video_points.surql")),
    (9, include_str!("009_point_curation.surql")),
];

pub(super) async fn run(db: &Surreal<Any>) -> Result<(), String> {
    let current = schema_version(db).await?;
    let latest = MIGRATIONS.last().unwrap().0;
    if current > latest {
        return Err(format!(
            "书库结构版本为 {current}，此应用版本最高支持 {latest}。请使用更新版本的 Sapere。"
        ));
    }
    for &(version, sql) in MIGRATIONS.iter().filter(|(version, _)| *version > current) {
        apply(db, version, sql).await?;
    }
    Ok(())
}

async fn schema_version(db: &Surreal<Any>) -> Result<i64, String> {
    db.query("RETURN $sapere_schema_version ?? 0;")
        .await
        .and_then(|mut response| response.take::<Option<i64>>(0))
        .map_err(database_error)?
        .ok_or_else(|| "无法读取书库结构版本。".into())
}

async fn apply(db: &Surreal<Any>, version: i64, sql: &str) -> Result<(), String> {
    // Recheck inside the transaction so a concurrent startup can safely retry.
    let query = format!(
        "BEGIN;
         IF ($sapere_schema_version ?? 0) < {version} {{
             {sql}
             DEFINE PARAM OVERWRITE $sapere_schema_version VALUE {version};
         }};
         COMMIT;"
    );
    write_transaction(|| db.query(query.as_str()))
        .await
        .map_err(|error| format!("无法应用书库结构迁移 {version:03}：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use surrealdb::engine::any;

    use crate::{books, db::Database, podcasts, youtube};

    #[test]
    fn upgrades_a_library_and_reopens_it() {
        crate::application_runtime().unwrap().block_on(async {
            let root = tempfile::tempdir().unwrap();
            let db = any::connect(format!(
                "surrealkv://{}",
                root.path().join("surrealdb").display()
            ))
            .await
            .unwrap();
            db.use_ns("sapere").use_db("library").await.unwrap();
            apply(
                &db,
                3,
                "DEFINE TABLE youtube_channel;
                 DEFINE TABLE youtube_video;
                 DEFINE FIELD avatar_url ON youtube_channel TYPE option<string>;
                 DEFINE FIELD channel_ref ON youtube_video TYPE option<record<youtube_channel>>;
                 DEFINE INDEX youtube_video_channel ON youtube_video FIELDS channel_ref;
                 CREATE youtube_channel:example SET channel_id = 'example', name = '频道';
                 CREATE youtube_video:`M7lc1UVf-VE` SET video_id = 'M7lc1UVf-VE',
                     title = '示例', channel = '旧频道名称', channel_ref = youtube_channel:example, description = '',
                     transcript = [{start_secs: 1, text: '文字稿'}];
                 CREATE book:example SET book_id = 'example', title = '书籍', authors = [], text_characters = 33;
                 CREATE podcast:example SET podcast_id = 'example', title = '节目';
                 CREATE episode:example SET episode_id = 'example', podcast = podcast:example, title = '单集';
                 CREATE point:example SET merge_position = 0, merged_into = point:merged, status = 'inbox';
                 CREATE point:curated SET status = 'useful', content = '保留的卡片', reviewed_at = 123;
                 CREATE point:uncurated SET status = 'skipped', content = '跳过的卡片', reviewed_at = 456;",
            )
            .await
            .unwrap();
            assert_eq!(schema_version(&db).await.unwrap(), 3);
            db.shutdown().await.unwrap();
            drop(db);

            for _ in 0..2 {
                let library = Database::open(root.path(), false).await.unwrap();
                assert_eq!(schema_version(&library.db).await.unwrap(), 9);
                let video = youtube::open_youtube_video(&library, "M7lc1UVf-VE")
                    .await
                    .unwrap();
                assert_eq!(video.channel, "频道");
                assert_eq!(video.channel_id, "example");
                assert_eq!(video.video_id, "M7lc1UVf-VE");
                assert_eq!(video.transcript.unwrap()[0].text, "文字稿");
                assert_eq!(books::list(&library).await.unwrap()[0].book_id, "example");
                assert_eq!(
                    podcasts::list_podcasts(&library).await.unwrap()[0].podcast_id,
                    "example"
                );
                let mut response = library.db.query(
                    "RETURN youtube_video:`M7lc1UVf-VE`.channel = youtube_channel:example
                     AND youtube_video:`M7lc1UVf-VE`.channel_ref = NONE
                     AND youtube_video:`M7lc1UVf-VE`.video_id = NONE
                     AND youtube_channel:example.channel_id = NONE
                     AND book:example.book_id = NONE AND book:example.text_characters = NONE
                     AND podcast:example.podcast_id = NONE AND episode:example.episode_id = NONE
                     AND point:example.merge_position = NONE AND point:example.merged_into = point:merged
                     AND point:example.status = 'pending'
                     AND point:curated.status = 'curated' AND point:curated.reviewed_at = 123
                     AND point:curated.content = '保留的卡片'
                     AND point:uncurated.status = 'uncurated' AND point:uncurated.reviewed_at = 456
                     AND point:uncurated.content = '跳过的卡片';",
                ).await.unwrap();
                assert_eq!(response.take::<Option<bool>>(0).unwrap(), Some(true));
                library.shutdown().await.unwrap();
            }
        });
    }

    #[test]
    fn rolls_back_schema_and_version_when_a_migration_fails() {
        crate::application_runtime().unwrap().block_on(async {
            let root = tempfile::tempdir().unwrap();
            let library = Database::open(root.path(), false).await.unwrap();
            assert_eq!(schema_version(&library.db).await.unwrap(), 9);

            let sql = "DEFINE TABLE migration_test; THROW 'migration failed';";
            let error = apply(&library.db, 10, sql).await.unwrap_err();
            assert!(error.contains("010"));
            assert!(error.contains("migration failed"));
            assert_eq!(schema_version(&library.db).await.unwrap(), 9);
            let mut response = library
                .db
                .query("RETURN (INFO FOR DB).tables.migration_test;")
                .await
                .unwrap();
            assert_eq!(response.take::<Option<String>>(0).unwrap(), None);

            apply(&library.db, 10, "DEFINE TABLE migration_test;")
                .await
                .unwrap();
            assert_eq!(schema_version(&library.db).await.unwrap(), 10);
            assert!(run(&library.db).await.unwrap_err().contains("最高支持 9"));
            library.shutdown().await.unwrap();
        });
    }
}

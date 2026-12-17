use surrealdb::{Surreal, engine::any::Any};

use super::{database_error, write_transaction};

// Released scripts are immutable. Append a new migration for each schema change.
// The baseline retains the schema version already used by development libraries.
const MIGRATIONS: &[(i64, &str)] = &[(4, include_str!("004_baseline.surql"))];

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

    use crate::database::Library;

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
                     title = '示例', channel_ref = youtube_channel:example, description = '';",
            )
            .await
            .unwrap();
            assert_eq!(schema_version(&db).await.unwrap(), 3);
            db.shutdown().await.unwrap();
            drop(db);

            for _ in 0..2 {
                let library = Library::open(root.path(), false).await.unwrap();
                assert_eq!(schema_version(&library.db).await.unwrap(), 4);
                let video = library.open_youtube_video("M7lc1UVf-VE").await.unwrap();
                assert_eq!(video.channel, "频道");
                assert_eq!(video.channel_id, "example");
                library.shutdown().await.unwrap();
            }
        });
    }

    #[test]
    fn rolls_back_schema_and_version_when_a_migration_fails() {
        crate::application_runtime().unwrap().block_on(async {
            let root = tempfile::tempdir().unwrap();
            let library = Library::open(root.path(), false).await.unwrap();
            assert_eq!(schema_version(&library.db).await.unwrap(), 4);

            let sql = "DEFINE TABLE migration_test; THROW 'migration failed';";
            let error = apply(&library.db, 5, sql).await.unwrap_err();
            assert!(error.contains("005"));
            assert!(error.contains("migration failed"));
            assert_eq!(schema_version(&library.db).await.unwrap(), 4);
            let mut response = library
                .db
                .query("RETURN (INFO FOR DB).tables.migration_test;")
                .await
                .unwrap();
            assert_eq!(response.take::<Option<String>>(0).unwrap(), None);

            apply(&library.db, 5, "DEFINE TABLE migration_test;")
                .await
                .unwrap();
            assert_eq!(schema_version(&library.db).await.unwrap(), 5);
            assert!(run(&library.db).await.unwrap_err().contains("最高支持 4"));
            library.shutdown().await.unwrap();
        });
    }
}

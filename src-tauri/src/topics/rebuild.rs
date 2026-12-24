use std::sync::atomic::Ordering;
use surrealdb::types::{RecordId, SurrealValue};

use crate::{
    ai::{AiConfig, ModelPreferences},
    db::{Database, database_error, write_transaction},
    settings::EmbeddingProgress,
};

use super::{
    store::{TOPIC_GUARD, TOPIC_WRITE, topic_mutation},
    vectors::DIMENSIONS,
};

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct PointInput {
    id: RecordId,
    content: String,
    topic: Option<RecordId>,
    status: String,
    merged_into: Option<RecordId>,
}

#[derive(Clone, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct PointVector {
    id: RecordId,
    embedding: Vec<f64>,
}

pub(crate) async fn rebuild_embeddings(
    db: &Database,
    saved: &AiConfig,
    models: &ModelPreferences,
    confirmed: bool,
    progress: impl Fn(EmbeddingProgress),
) -> Result<(), String> {
    let points: Vec<PointInput> = db
        .db
        .query("SELECT id, content, topic, status, merged_into FROM point ORDER BY id;")
        .await
        .and_then(|mut r| r.take(0))
        .map_err(database_error)?;
    let total = points.len();
    if total > 0 && !confirmed {
        return Err("切换向量模型需要确认重建知识库向量。".into());
    }
    let embedding = saved.embedding(&models.embedding_model)?;
    let mut vectors = Vec::with_capacity(total);
    progress(EmbeddingProgress {
        completed: 0,
        total,
        committing: false,
    });
    for batch in points.chunks(10) {
        if db.cancel_embedding.load(Ordering::Acquire) {
            return Err("已取消向量重建。".into());
        }
        let input = batch
            .iter()
            .map(|point| point.content.clone())
            .collect::<Vec<_>>();
        let mut attempts = 0;
        let result = loop {
            match embedding.embed_points(&input).await {
                Ok(result) => break result,
                Err(error) => {
                    if db.cancel_embedding.load(Ordering::Acquire) {
                        return Err("已取消向量重建。".into());
                    }
                    attempts += 1;
                    if attempts >= 3 {
                        return Err(error);
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(attempts)).await;
                }
            }
        };
        vectors.extend(
            batch
                .iter()
                .zip(result)
                .map(|(point, embedding)| PointVector {
                    id: point.id.clone(),
                    embedding,
                }),
        );
        progress(EmbeddingProgress {
            completed: vectors.len(),
            total,
            committing: false,
        });
    }
    let _access = db.access.lock().await;
    if db.cancel_embedding.load(Ordering::Acquire) {
        return Err("已取消向量重建。".into());
    }
    progress(EmbeddingProgress {
        completed: total,
        total,
        committing: true,
    });
    commit_rebuilt_embeddings(db, &points, &vectors, models).await
}

// The caller holds both the vector write lock and the database access lock.
async fn commit_rebuilt_embeddings(
    db: &Database,
    points: &[PointInput],
    vectors: &[PointVector],
    models: &ModelPreferences,
) -> Result<(), String> {
    let mut mutation = topic_mutation(db).await?;
    for topic in &mut mutation.topics {
        topic.vector_sum = vec![0.0; DIMENSIONS];
        topic.vector_count = 0;
        mutation.changed.insert(topic.id.clone());
    }
    for (point, vector) in points.iter().zip(vectors) {
        if point.status == "curated" && point.merged_into.is_none() {
            mutation.add(point.topic.as_ref(), Some(&vector.embedding))?;
        }
    }
    write_transaction(|| {
        db.db
            .query(format!(
                "BEGIN;
            {TOPIC_GUARD}
            FOR $vector IN $vectors {{
                LET $updated = UPDATE $vector.id SET embedding = $vector.embedding RETURN VALUE id;
                IF array::len($updated) != 1 {{ THROW '知识卡片已更新，请重新重建向量。'; }};
            }};
            {TOPIC_WRITE}
            UPSERT setting:app SET models = $models RETURN NONE;
            COMMIT;"
            ))
            .bind(("vectors", vectors.to_vec()))
            .bind(("topic_revision", mutation.revision))
            .bind(("topic_updates", mutation.updates()))
            .bind(("topic_changed", true))
            .bind(("models", models.clone()))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{self, SettingsState};
    use crate::topics::store::{classification_state, topic_aggregates};

    #[test]
    fn rebuilding_vectors_commits_model_and_topic_sums_together() {
        crate::application_runtime().unwrap().block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let db = Database::open(directory.path(), false).await.unwrap();
            let settings_state = SettingsState::default();
            let mut old = vec![0.0; DIMENSIONS];
            old[0] = 1.0;
            let mut next = vec![0.0; DIMENSIONS];
            next[1] = 1.0;
            db.db
                .query(
                    "CREATE topic:sample SET name = '主题', created_at = 0, vector_sum = $old, vector_count = 1;
                CREATE point:active SET content = '已沉淀', topic = topic:sample, status = 'curated', embedding = $old;
                CREATE point:hidden SET content = '旧卡片', topic = topic:sample, status = 'curated', merged_into = point:active, embedding = $old;
                CREATE point:pending SET content = '待回顾', status = 'pending';",
                )
                .bind(("old", old.clone()))
                .await
                .unwrap()
                .check()
                .unwrap();
            let points: Vec<PointInput> = db
                .db
                .query("SELECT id, content, topic, status, merged_into FROM point ORDER BY id;")
                .await
                .unwrap()
                .take(0)
                .unwrap();
            let mut vectors = points
                .iter()
                .map(|point| PointVector {
                    id: point.id.clone(),
                    embedding: next.clone(),
                })
                .collect::<Vec<_>>();
            let models = ModelPreferences {
                embedding_model: "text-embedding-v4".into(),
                ..Default::default()
            };

            let result =
                settings::save_model_preferences(&db, &settings_state, models.clone(), false, |_| {})
                    .await;
            assert!(result.err().expect("confirmation required").contains("确认重建"));
            assert_eq!(
                settings::get_settings(&db).await.unwrap().models.embedding_model,
                "gemini-embedding-2"
            );
            let _vectors = db.vector_access.write().await;
            let _access = db.access.lock().await;
            assert!(db.vector_guard().is_err());

            // A later write that fails must also roll back earlier vector writes.
            let last_id = vectors.last().unwrap().id.clone();
            vectors.last_mut().unwrap().id = RecordId::new("point", "missing");
            assert!(
                commit_rebuilt_embeddings(&db, &points, &vectors, &models)
                    .await
                    .is_err()
            );
            let previous: Vec<Vec<f64>> = db
                .db
                .query("SELECT VALUE embedding FROM point WHERE embedding != NONE ORDER BY id;")
                .await
                .unwrap()
                .take(0)
                .unwrap();
            assert_eq!(previous, vec![old.clone(), old.clone()]);
            assert_eq!(
                settings::get_settings(&db).await.unwrap().models.embedding_model,
                "gemini-embedding-2"
            );
            assert_eq!(topic_aggregates(&db).await.unwrap()[0].vector_sum, old);

            vectors.last_mut().unwrap().id = last_id;
            commit_rebuilt_embeddings(&db, &points, &vectors, &models)
                .await
                .unwrap();
            let updated: Vec<Vec<f64>> = db
                .db
                .query("SELECT VALUE embedding FROM point ORDER BY id;")
                .await
                .unwrap()
                .take(0)
                .unwrap();
            assert_eq!(updated, vec![next.clone(); 3]);
            let topic = topic_aggregates(&db).await.unwrap().remove(0);
            assert_eq!(topic.vector_sum, next);
            assert_eq!(topic.vector_count, 1);
            assert_eq!(settings::get_settings(&db).await.unwrap().models, models);
            assert_eq!(classification_state(&db).await.unwrap().revision, 1);
            drop(_access);
            drop(_vectors);
            db.shutdown().await.unwrap();
        });
    }
}

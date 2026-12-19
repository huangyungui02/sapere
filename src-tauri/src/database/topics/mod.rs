mod classification;
mod vectors;

use std::collections::HashSet;

use serde::Serialize;
use surrealdb::types::{RecordId, SurrealValue, Value};

use super::{Library, database_error, points::PointRetention, write_transaction};
use vectors::{DIMENSIONS, best_topic, normalize};

pub(crate) use classification::ClassificationResult;

// Every classification-changing transaction checks the revision before writing.
// Writing the same state record also makes concurrent transactions conflict.
pub(super) const TOPIC_GUARD: &str = "
    IF classification_state:topics.revision != $topic_revision {
        THROW '知识分类数据已更新，请重试。';
    };";
pub(super) const TOPIC_WRITE: &str = "
    FOR $aggregate IN $topic_updates {
        UPDATE $aggregate.id SET vector_sum = $aggregate.vector_sum,
            vector_count = $aggregate.vector_count RETURN NONE;
    };
    IF $topic_changed {
        UPDATE classification_state:topics SET revision += 1 RETURN NONE;
    };";

#[derive(Clone, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(super) struct Aggregate {
    id: RecordId,
    name: String,
    vector_sum: Vec<f64>,
    vector_count: i64,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ClassificationState {
    revision: i64,
    classified_revision: Option<i64>,
    algorithm_version: Option<i64>,
}

#[derive(Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct Topic {
    topic_id: String,
    name: String,
    member_count: usize,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(super) struct TopicPoint {
    pub(super) id: RecordId,
    pub(super) topic: Option<RecordId>,
    pub(super) status: String,
    pub(super) merged_into: Option<RecordId>,
    pub(super) is_merge: Option<bool>,
    pub(super) embedding: Option<Vec<f64>>,
}

impl TopicPoint {
    pub(super) fn active(&self) -> bool {
        self.status == "curated" && self.merged_into.is_none()
    }
}

pub(super) struct TopicMutation {
    pub(super) revision: i64,
    topics: Vec<Aggregate>,
    changed: HashSet<RecordId>,
    pub(super) dirty: bool,
}

impl TopicMutation {
    pub(super) fn updates(&self) -> Vec<Aggregate> {
        self.topics
            .iter()
            .filter(|t| self.changed.contains(&t.id))
            .cloned()
            .collect()
    }

    pub(super) fn match_embedding(&self, embedding: Option<&[f64]>) -> Option<RecordId> {
        let unit = normalize(embedding?)?;
        best_topic(&unit, &self.topics)
    }

    pub(super) fn remove(&mut self, point: &TopicPoint) -> Result<(), String> {
        if point.active() {
            self.dirty = true;
            self.adjust(point.topic.as_ref(), point.embedding.as_deref(), -1)?;
        }
        Ok(())
    }

    pub(super) fn add(
        &mut self,
        topic: Option<&RecordId>,
        embedding: Option<&[f64]>,
    ) -> Result<(), String> {
        self.dirty = true;
        self.adjust(topic, embedding, 1)
    }

    fn adjust(
        &mut self,
        topic: Option<&RecordId>,
        embedding: Option<&[f64]>,
        delta: i64,
    ) -> Result<(), String> {
        let Some(topic) = topic else {
            return Ok(());
        };
        let Some(unit) = embedding.and_then(normalize) else {
            return Ok(());
        };
        let aggregate = self
            .topics
            .iter_mut()
            .find(|t| &t.id == topic)
            .ok_or("找不到知识卡片所属的主题。")?;
        adjust_aggregate(aggregate, &unit, delta)?;
        self.changed.insert(topic.clone());
        Ok(())
    }
}

fn adjust_aggregate(topic: &mut Aggregate, unit: &[f64], delta: i64) -> Result<(), String> {
    let count = topic.vector_count + delta;
    if count < 0
        || topic.vector_sum.len() != DIMENSIONS
        || topic.vector_sum.iter().any(|v| !v.is_finite())
    {
        return Err("知识主题的向量汇总异常，需要重新计算。".into());
    }
    topic.vector_count = count;
    if count == 0 {
        topic.vector_sum.fill(0.0);
    } else {
        for (sum, value) in topic.vector_sum.iter_mut().zip(unit) {
            *sum += value * delta as f64;
        }
    }
    Ok(())
}

impl Library {
    async fn classification_state(&self) -> Result<ClassificationState, String> {
        self.db
            .query("SELECT * FROM ONLY classification_state:topics;")
            .await
            .and_then(|mut r| r.take::<Option<ClassificationState>>(0))
            .map_err(database_error)?
            .ok_or_else(|| "缺少知识分类状态。".into())
    }

    async fn topic_aggregates(&self) -> Result<Vec<Aggregate>, String> {
        self.db
            .query("SELECT id, name, vector_sum, vector_count FROM topic ORDER BY id;")
            .await
            .and_then(|mut r| r.take(0))
            .map_err(database_error)
    }

    pub async fn list_topics(&self) -> Result<Vec<Topic>, String> {
        let _access = self.access.lock().await;
        self.db.query("SELECT <string> record::id(id) AS topic_id, name,
            (SELECT count() FROM point WHERE topic = $parent.id AND status = 'curated' AND merged_into = NONE GROUP ALL)[0].count ?? 0 AS member_count
            FROM topic ORDER BY name, topic_id;")
            .await.and_then(|mut r| r.take(0)).map_err(database_error)
    }

    pub(super) async fn topic_mutation(&self) -> Result<TopicMutation, String> {
        let revision = self.classification_state().await?.revision;
        Ok(TopicMutation {
            revision,
            topics: self.topic_aggregates().await?,
            changed: HashSet::new(),
            dirty: false,
        })
    }

    pub(super) async fn topic_points(&self, target: Value) -> Result<Vec<TopicPoint>, String> {
        self.db
            .query("SELECT id, topic, status, merged_into, is_merge, embedding FROM $target;")
            .bind(("target", target))
            .await
            .and_then(|mut r| r.take(0))
            .map_err(database_error)
    }

    pub(super) async fn source_topic_deletion(
        &self,
        source_query: &str,
        source: RecordId,
        retention: PointRetention,
    ) -> Result<TopicMutation, String> {
        let mut mutation = self.topic_mutation().await?;
        // Even deleting hidden sources affects the set of points available for restoration.
        mutation.dirty = !matches!(retention, PointRetention::KeepAll);
        if matches!(retention, PointRetention::DeleteAll) {
            let points: Vec<TopicPoint> = self.db.query(format!(
                "SELECT id, topic, status, merged_into, is_merge, embedding FROM point WHERE source IN ({source_query}) AND topic != NONE AND status = 'curated' AND merged_into = NONE;"
            )).bind(("source_record", source)).await.and_then(|mut r| r.take(0)).map_err(database_error)?;
            for point in &points {
                mutation.remove(point)?;
            }
        }
        Ok(mutation)
    }

    // Rebuild all sums from the authoritative point membership if repair is needed.
    #[allow(dead_code)]
    pub(super) async fn rebuild_topic_aggregates(&self) -> Result<(), String> {
        let _access = self.access.lock().await;
        let mut mutation = self.topic_mutation().await?;
        for topic in &mut mutation.topics {
            topic.vector_sum = vec![0.0; DIMENSIONS];
            topic.vector_count = 0;
            mutation.changed.insert(topic.id.clone());
        }
        let points: Vec<TopicPoint> = self.db.query("SELECT id, topic, status, merged_into, is_merge, embedding FROM point WHERE topic != NONE AND status = 'curated' AND merged_into = NONE;")
            .await.and_then(|mut r| r.take(0)).map_err(database_error)?;
        for point in &points {
            mutation.add(point.topic.as_ref(), point.embedding.as_deref())?;
        }
        write_transaction(|| {
            self.db
                .query(format!("BEGIN; {TOPIC_GUARD} {TOPIC_WRITE} COMMIT;"))
                .bind(("topic_revision", mutation.revision))
                .bind(("topic_updates", mutation.updates()))
                .bind(("topic_changed", true))
        })
        .await
    }
}

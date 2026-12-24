use std::time::Duration;

use rig_core::{DynModel, operation::Embedding};

use super::providers::{Credentials, bailian, gemini};

pub(crate) const EMBEDDING_DIMENSIONS: usize = 768;

#[derive(Clone)]
pub(crate) struct EmbeddingModel {
    pub(crate) id: String,
    model: DynModel<Embedding>,
    prepare_input: fn(&str) -> String,
}

impl EmbeddingModel {
    pub(super) fn new(id: &str, credentials: Credentials) -> Self {
        let (model, prepare_input): (_, fn(&str) -> String) = match credentials {
            Credentials::Gemini(key) => (gemini::embedding(&key, id), gemini::embedding_input),
            Credentials::Bailian { key, base_url } => {
                (bailian::embedding(&key, &base_url, id), str::to_owned)
            }
        };
        Self {
            id: id.to_owned(),
            model,
            prepare_input,
        }
    }

    pub(crate) async fn embed_points(&self, points: &[String]) -> Result<Vec<Vec<f64>>, String> {
        let mut vectors = Vec::with_capacity(points.len());
        for batch in points.chunks(10) {
            let inputs = batch
                .iter()
                .map(|point| (self.prepare_input)(point))
                .collect::<Vec<_>>();
            let response = tokio::time::timeout(Duration::from_secs(30), self.model.call(inputs))
                .await
                .map_err(|_| format!("{} 向量请求超时。", self.id))?
                .map_err(|error| format!("{} 向量请求失败：{error}", self.id))?;
            let mut batch_vectors: Vec<_> = response
                .embeddings
                .into_iter()
                .map(|embedding| embedding.vec)
                .collect();
            if batch_vectors.len() != batch.len()
                || batch_vectors.iter().any(|vector| {
                    vector.len() != EMBEDDING_DIMENSIONS
                        || vector.iter().any(|v| !v.is_finite())
                        || vector.iter().all(|v| *v == 0.0)
                })
            {
                return Err(format!("{} 返回了无效向量。", self.id));
            }
            vectors.append(&mut batch_vectors);
        }
        Ok(vectors)
    }
}

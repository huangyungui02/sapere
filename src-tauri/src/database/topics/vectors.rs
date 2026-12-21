use super::store::Aggregate;
use surrealdb::types::RecordId;

pub(super) const DIMENSIONS: usize = crate::providers::gemini::EMBEDDING_DIMENSIONS;
// Calibrated on 243 active curated Sapere embeddings.
pub(super) const MIN_SIMILARITY: f64 = 0.80;
pub(super) const MIN_TOPIC_SIZE: usize = 5;

pub(super) fn normalize(vector: &[f64]) -> Option<Vec<f64>> {
    if vector.len() != DIMENSIONS || vector.iter().any(|x| !x.is_finite()) {
        return None;
    }
    // Scaling avoids overflow and underflow even for unusually large or tiny inputs.
    let scale = vector.iter().map(|x| x.abs()).fold(0.0, f64::max);
    if scale == 0.0 {
        return None;
    }
    let norm = vector
        .iter()
        .map(|x| (x / scale).powi(2))
        .sum::<f64>()
        .sqrt();
    Some(vector.iter().map(|x| (x / scale) / norm).collect())
}

pub(super) fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// Aggregates are sorted by ID. Strict comparison preserves the first ID on ties.
pub(super) fn best_topic(unit: &[f64], topics: &[Aggregate]) -> Option<RecordId> {
    let mut best = None;
    let mut best_score = MIN_SIMILARITY;
    for topic in topics {
        if topic.vector_count <= 0 || topic.vector_sum.len() != DIMENSIONS {
            continue;
        }
        let score = (dot(unit, &topic.vector_sum) / topic.vector_count as f64).clamp(-1.0, 1.0);
        if score >= MIN_SIMILARITY && (best.is_none() || score > best_score) {
            best = Some(topic.id.clone());
            best_score = score;
        }
    }
    best
}

pub(super) fn cluster(vectors: &[&[f64]]) -> Result<Vec<Vec<usize>>, String> {
    let n = vectors.len();
    if n < MIN_TOPIC_SIZE {
        return Ok(Vec::new());
    }
    let length = n
        .checked_mul(n - 1)
        .map(|x| x / 2)
        .ok_or("聚类规模过大。")?;
    let bytes = length
        .checked_mul(std::mem::size_of::<f32>())
        .ok_or("聚类规模过大。")?;
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    // Reserve headroom for the clustering workspace and the rest of the app.
    if bytes as u64 > system.available_memory() / 2 {
        return Err("可用内存不足，无法完成本次知识分类。".into());
    }
    let mut distances = Vec::new();
    distances
        .try_reserve_exact(length)
        .map_err(|_| "无法分配聚类距离矩阵。")?;
    for (i, a) in vectors.iter().enumerate() {
        for b in &vectors[i + 1..] {
            distances.push((1.0 - dot(a, b).clamp(-1.0, 1.0)) as f32);
        }
    }
    let tree = kodama::linkage(&mut distances, n, kodama::Method::Average);
    // A dendrogram step refers to either an original observation or an earlier step.
    // Track each cluster's representative and union only merges below the cut.
    let mut parent: Vec<usize> = (0..n).collect();
    let mut representatives: Vec<usize> = (0..n).collect();
    for step in tree.steps() {
        if step.dissimilarity > (1.0 - MIN_SIMILARITY) as f32 {
            break;
        }
        let a = root(&mut parent, representatives[step.cluster1]);
        let b = root(&mut parent, representatives[step.cluster2]);
        parent[b] = a;
        representatives.push(a);
    }
    let mut groups = vec![Vec::new(); n];
    for i in 0..n {
        groups[root(&mut parent, i)].push(i);
    }
    Ok(groups
        .into_iter()
        .filter(|g| g.len() >= MIN_TOPIC_SIZE)
        .collect())
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

use std::collections::HashSet;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::{db::Database, points, settings};

use super::source::{
    ContentSource, content_record, generate_from_source, load_content_context, source_text,
};

const POINTS_PROMPT: &str = "从资料中提取最有价值的观点、知识或启发，填入 points。每条知识卡片控制在三句话以内，必须脱离原文上下文也能独立理解，意思完整、清晰易懂。宁缺毋滥，没有值得积累的内容可以返回空数组。";

#[derive(Deserialize, JsonSchema)]
struct ExtractedPoints {
    points: Vec<String>,
}

pub(super) async fn extract_points(db: &Database, source: &ContentSource) -> Result<(), String> {
    let _vectors = db.vector_guard()?;
    let record = content_record(db, source).await?;
    let lock = db.chat_lock(record.clone()).await;
    let _guard = lock.lock().await;
    let context = load_content_context(db, source, record.clone()).await?;
    let input = source_text(&context)?;
    let model = settings::text_model(db).await?;
    let result: ExtractedPoints = generate_from_source(&model, &input, POINTS_PROMPT).await?;
    let mut seen = HashSet::new();
    let extracted: Vec<String> = result
        .points
        .into_iter()
        .map(|point| point.trim().to_owned())
        .filter(|point| !point.is_empty() && seen.insert(point.clone()))
        .collect();
    points::append_source_points(
        db,
        record,
        &extracted,
        settings::embedding_model(db).await.ok(),
    )
    .await
}

pub(super) async fn add_point(
    db: &Database,
    source: &ContentSource,
    content: &str,
) -> Result<(), String> {
    let content = content.trim();
    if content.is_empty() {
        return Err("请输入知识卡片内容。".into());
    }
    let record = content_record(db, source).await?;
    let _vectors = db.vector_guard()?;
    points::append_curated_source_point(
        db,
        record,
        content.to_owned(),
        settings::embedding_model(db).await.ok(),
    )
    .await
}

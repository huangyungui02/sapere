use schemars::JsonSchema;
use serde::Deserialize;
use surrealdb::types::RecordId;

use crate::{
    db::{Database, database_error},
    settings,
};

use super::source::{
    ContentSource, content_record, generate_from_source, load_content_context, source_text,
};

const SUMMARY_PROMPT: &str = "以 Markdown 格式生成一份简明易读的摘要，用于快速了解和把握全文核心内容。摘要无需顶层标题，但可以有三级标题、列表、粗体等组合。将摘要正文填入 summary。";

#[derive(Deserialize, JsonSchema)]
struct Summary {
    summary: String,
}

pub(super) async fn generate_summary(
    db: &Database,
    source: &ContentSource,
) -> Result<String, String> {
    let record = content_record(db, source).await?;
    let lock = db.chat_lock(record.clone()).await;
    let _guard = lock.lock().await;
    let context = load_content_context(db, source, record.clone()).await?;
    if let Some(summary) = context.summary.as_ref() {
        return Ok(summary.clone());
    }
    let input = source_text(&context)?;
    let model = settings::text_model(db).await?;
    let summary: Summary = generate_from_source(&model, &input, SUMMARY_PROMPT).await?;
    save_source_summary(db, record, &summary.summary).await
}

pub(crate) async fn save_source_summary(
    db: &Database,
    source: RecordId,
    summary: &str,
) -> Result<String, String> {
    let summary = summary.trim();
    if summary.is_empty() {
        return Err("摘要不能为空。".into());
    }
    let _access = db.access.lock().await;
    db.db
        .query(
            "UPDATE ONLY $source SET summary = summary ?? $summary
             WHERE record::tb(id) = 'chapter' OR array::len(transcript ?? []) > 0
             RETURN VALUE summary;",
        )
        .bind(("source", source))
        .bind(("summary", summary.to_owned()))
        .await
        .and_then(|mut response| response.take::<Option<String>>(0))
        .map_err(database_error)?
        .ok_or_else(|| "这项资料已被删除或缺少文字稿。".into())
}

use std::time::Duration;

use serde::Serialize;
use surrealdb::types::{RecordId, SurrealValue};
use uuid::Uuid;

use crate::providers::gemini::{ChatTurn, GeminiClient};

use super::{
    Library, PointChatDelta, PointMessage, database_error,
    points::{now_millis, resolve_chat_model, resolve_thinking_level},
};

#[derive(Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct Thought {
    thought_id: String,
    title: String,
    messages: Vec<PointMessage>,
    updated_at: i64,
}

const SELECT_FIELDS: &str = "<string> record::id(id) AS thought_id, title, messages, updated_at";

fn thought_record(id: &str) -> Result<RecordId, String> {
    let id = Uuid::parse_str(id).map_err(|_| "无效的思考 ID。")?;
    Ok(RecordId::new("thought", id.to_string()))
}

fn initial_title(message: &str) -> String {
    let text = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = text.chars();
    let title: String = chars.by_ref().take(32).collect();
    if chars.next().is_some() {
        format!("{title}…")
    } else {
        title
    }
}

impl Library {
    pub(crate) async fn list_thoughts(&self) -> Result<Vec<Thought>, String> {
        self.db
            .query(format!(
                "SELECT {SELECT_FIELDS} FROM thought ORDER BY updated_at DESC;"
            ))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(crate) async fn create_thought(&self, message: &str) -> Result<Thought, String> {
        if message.trim().is_empty() {
            return Err("请输入想讨论的问题。".into());
        }
        let id = Uuid::new_v4().to_string();
        let record = thought_record(&id)?;
        self.db
            .query(format!(
                "CREATE ONLY $record SET title = $title, messages = [], updated_at = $now
                 RETURN {SELECT_FIELDS};"
            ))
            .bind(("record", record))
            .bind(("title", initial_title(message)))
            .bind(("now", now_millis()))
            .await
            .and_then(|mut response| response.take::<Option<Thought>>(0))
            .map_err(database_error)?
            .ok_or_else(|| "无法创建思考。".into())
    }

    pub(crate) async fn rename_thought(&self, id: &str, title: &str) -> Result<Thought, String> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err("标题须为 1 至 120 字。".into());
        }
        let record = thought_record(id)?;
        let lock = self.chat_lock(record.clone()).await;
        let _chat = lock.lock().await;
        self.db
            .query(format!(
                "UPDATE ONLY $record SET title = $title RETURN {SELECT_FIELDS};"
            ))
            .bind(("record", record))
            .bind(("title", title.to_owned()))
            .await
            .and_then(|mut response| response.take::<Option<Thought>>(0))
            .map_err(database_error)?
            .ok_or_else(|| "找不到这条思考。".into())
    }

    pub(crate) async fn delete_thought(&self, id: &str) -> Result<(), String> {
        let record = thought_record(id)?;
        let lock = self.chat_lock(record.clone()).await;
        let _chat = lock.lock().await;
        self.db
            .query("DELETE $record RETURN NONE;")
            .bind(("record", record))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }

    pub(crate) async fn chat_thought(
        &self,
        id: &str,
        message: &str,
        model: Option<&str>,
        thinking_level: Option<&str>,
        mut on_delta: impl FnMut(PointChatDelta) + Send,
    ) -> Result<Thought, String> {
        let message = message.trim();
        if message.is_empty() {
            return Err("请输入想讨论的问题。".into());
        }
        let model = resolve_chat_model(model)?;
        let thinking = resolve_thinking_level(model, thinking_level);
        let record = thought_record(id)?;
        let lock = self.chat_lock(record.clone()).await;
        let _chat = lock.lock().await;
        let thought: Thought = self
            .db
            .query(format!("SELECT {SELECT_FIELDS} FROM ONLY $record;"))
            .bind(("record", record.clone()))
            .await
            .and_then(|mut response| response.take::<Option<Thought>>(0))
            .map_err(database_error)?
            .ok_or("找不到这条思考。")?;

        let mut messages = thought.messages;
        let mut turns: Vec<_> = messages
            .iter()
            .map(|item| ChatTurn {
                role: if item.role == "assistant" {
                    "model"
                } else {
                    "user"
                },
                text: item.content.clone(),
            })
            .collect();
        turns.push(ChatTurn {
            role: "user",
            text: message.to_owned(),
        });

        let user_timestamp = now_millis();
        let client = GeminiClient::new(self.resolve_gemini_api_key().await?)?;
        let reply = client
            .stream_chat(
                model,
                "你是 Sapere 中的 AI 助手。请根据用户的问题和对话历史提供清晰、准确的回答。",
                &turns,
                thinking,
                Duration::from_secs(120),
                |piece| {
                    on_delta(PointChatDelta {
                        delta: piece.to_owned(),
                    })
                },
            )
            .await?;
        let updated_at = now_millis();
        messages.push(PointMessage {
            role: "user".into(),
            content: message.to_owned(),
            created_at: user_timestamp,
        });
        messages.push(PointMessage {
            role: "assistant".into(),
            content: reply,
            created_at: updated_at,
        });
        self.save_thought_messages(record, messages, updated_at)
            .await
    }

    async fn save_thought_messages(
        &self,
        record: RecordId,
        messages: Vec<PointMessage>,
        updated_at: i64,
    ) -> Result<Thought, String> {
        self.db
            .query(format!(
                "UPDATE ONLY $record SET messages = $messages, updated_at = $now RETURN {SELECT_FIELDS};"
            ))
            .bind(("record", record))
            .bind(("messages", messages))
            .bind(("now", updated_at))
            .await
            .and_then(|mut response| response.take::<Option<Thought>>(0))
            .map_err(database_error)?
            .ok_or_else(|| "这条思考已删除。".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thought_sessions_keep_independent_histories_across_restarts() {
        crate::application_runtime().unwrap().block_on(async {
            let root = tempfile::tempdir().unwrap();
            let library = Library::open(root.path(), false).await.unwrap();
            let first = library.create_thought("  如何学习？  ").await.unwrap();
            let second = library.create_thought("另一个问题").await.unwrap();
            assert_eq!(first.title, "如何学习？");
            assert_ne!(first.thought_id, second.thought_id);

            let messages = vec![
                PointMessage {
                    role: "user".into(),
                    content: "如何学习？".into(),
                    created_at: 1,
                },
                PointMessage {
                    role: "assistant".into(),
                    content: "主动回忆。".into(),
                    created_at: 2,
                },
            ];
            let updated = library
                .save_thought_messages(
                    thought_record(&first.thought_id).unwrap(),
                    messages.clone(),
                    now_millis() + 1000,
                )
                .await
                .unwrap();
            assert_eq!(updated.messages, messages);
            library
                .rename_thought(&first.thought_id, "学习方法")
                .await
                .unwrap();
            library.shutdown().await.unwrap();
            drop(library);

            let library = Library::open(root.path(), false).await.unwrap();
            let sessions = library.list_thoughts().await.unwrap();
            assert_eq!(sessions.len(), 2);
            assert_eq!(sessions[0].title, "学习方法");
            assert_eq!(sessions[0].messages, messages);
            assert!(sessions[1].messages.is_empty());
            library.delete_thought(&first.thought_id).await.unwrap();
            let sessions = library.list_thoughts().await.unwrap();
            assert_eq!(sessions.len(), 1);
            assert_eq!(sessions[0].thought_id, second.thought_id);
            library.shutdown().await.unwrap();
        });
    }
}

use rig_core::message::Message;
use serde::Serialize;
use surrealdb::types::{RecordId, SurrealValue};
use uuid::Uuid;

use crate::database::{
    Library, PointMessage, database_error,
    points::{now_millis, resolve_chat_model, resolve_thinking_level},
};

use super::{
    agent,
    searches::{self, ThoughtSearch, ThoughtSearchResult},
};

#[derive(Serialize)]
pub(crate) struct Thought {
    thought_id: String,
    title: String,
    messages: Vec<PointMessage>,
    searches: Vec<Vec<ThoughtSearch>>,
    updated_at: i64,
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ThoughtRow {
    thought_id: String,
    title: String,
    messages: Vec<PointMessage>,
    agent_history: Option<String>,
    updated_at: i64,
}

impl From<ThoughtRow> for Thought {
    fn from(row: ThoughtRow) -> Self {
        let history: Vec<Message> = row
            .agent_history
            .as_deref()
            .and_then(|history| serde_json::from_str(history).ok())
            .unwrap_or_default();
        Self {
            thought_id: row.thought_id,
            title: row.title,
            searches: searches::project(&history, &row.messages),
            messages: row.messages,
            updated_at: row.updated_at,
        }
    }
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ThoughtContext {
    messages: Vec<PointMessage>,
    agent_history: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ThoughtChatEvent {
    Delta {
        delta: String,
    },
    Searching {
        search: ThoughtSearch,
    },
    SearchResult {
        id: String,
        result: ThoughtSearchResult,
    },
    Thinking,
}

impl ThoughtContext {
    fn history(&self) -> Result<Vec<Message>, String> {
        match &self.agent_history {
            Some(history) => serde_json::from_str(history)
                .map_err(|error| format!("无法读取思考对话历史：{error}")),
            None => Ok(self
                .messages
                .iter()
                .map(|item| {
                    if item.role == "assistant" {
                        Message::assistant(&item.content)
                    } else {
                        Message::user(&item.content)
                    }
                })
                .collect()),
        }
    }
}

const SELECT_FIELDS: &str =
    "<string> record::id(id) AS thought_id, title, messages, agent_history, updated_at";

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
            .and_then(|mut response| response.take::<Vec<ThoughtRow>>(0))
            .map(|rows| rows.into_iter().map(Thought::from).collect())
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
            .and_then(|mut response| response.take::<Option<ThoughtRow>>(0))
            .map_err(database_error)?
            .map(Thought::from)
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
            .and_then(|mut response| response.take::<Option<ThoughtRow>>(0))
            .map_err(database_error)?
            .map(Thought::from)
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
        on_event: impl FnMut(ThoughtChatEvent) + Send,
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
        let thought: ThoughtContext = self
            .db
            .query("SELECT messages, agent_history FROM ONLY $record;")
            .bind(("record", record.clone()))
            .await
            .and_then(|mut response| response.take::<Option<ThoughtContext>>(0))
            .map_err(database_error)?
            .ok_or("找不到这条思考。")?;

        let mut history = thought.history()?;
        let mut messages = thought.messages;
        let user_timestamp = now_millis();
        let (reply, new_messages) = agent::run(
            self.db.clone(),
            self.resolve_gemini_api_key().await?,
            model,
            thinking,
            history.clone(),
            message,
            on_event,
        )
        .await?;
        history.extend(new_messages);
        let agent_history = serde_json::to_string(&history)
            .map_err(|error| format!("无法保存思考对话历史：{error}"))?;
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
        self.save_thought_messages(record, messages, Some(agent_history), updated_at)
            .await
    }

    async fn save_thought_messages(
        &self,
        record: RecordId,
        messages: Vec<PointMessage>,
        agent_history: Option<String>,
        updated_at: i64,
    ) -> Result<Thought, String> {
        self.db
            .query(format!(
                "UPDATE ONLY $record SET messages = $messages, agent_history = $history, updated_at = $now RETURN {SELECT_FIELDS};"
            ))
            .bind(("record", record))
            .bind(("messages", messages))
            .bind(("history", agent_history))
            .bind(("now", updated_at))
            .await
            .and_then(|mut response| response.take::<Option<ThoughtRow>>(0))
            .map_err(database_error)?
            .map(Thought::from)
            .ok_or_else(|| "这条思考已删除。".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::message::{AssistantContent, AssistantMessage, ToolName, ToolResultContent};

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
                    None,
                    now_millis() + 1000,
                )
                .await
                .unwrap();
            assert_eq!(updated.messages, messages);
            assert!(updated.searches.iter().all(Vec::is_empty));
            let record = thought_record(&first.thought_id).unwrap();
            let context: ThoughtContext = library
                .db
                .query("SELECT messages, agent_history FROM ONLY $record;")
                .bind(("record", record.clone()))
                .await
                .unwrap()
                .take::<Option<ThoughtContext>>(0)
                .unwrap()
                .unwrap();
            assert_eq!(
                context.history().unwrap(),
                vec![
                    Message::user("如何学习？"),
                    Message::assistant("主动回忆。")
                ]
            );

            let call = AssistantContent::tool_call(
                "call-1",
                ToolName::new("search_knowledge").unwrap(),
                serde_json::json!({"query": "学习方法"}),
            )
            .with_native(serde_json::json!({
                "functionCall": {"name": "search_knowledge", "args": {"query": "学习方法"}},
                "thoughtSignature": "c2lnbmF0dXJl"
            }));
            let result = call
                .as_tool_call()
                .unwrap()
                .result(vec![ToolResultContent::text("主动回忆。")]);
            let history = vec![
                Message::user("如何学习？"),
                Message::Assistant(AssistantMessage::new(vec![call])),
                Message::tool_results(vec![result]),
                Message::assistant("主动回忆。"),
            ];
            library
                .save_thought_messages(
                    record,
                    messages.clone(),
                    Some(serde_json::to_string(&history).unwrap()),
                    now_millis() + 1000,
                )
                .await
                .unwrap();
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
            assert!(sessions[0].searches[0].is_empty());
            let search = &sessions[0].searches[1][0];
            assert_eq!(search.query, "学习方法");
            assert!(matches!(&search.result, Some(ThoughtSearchResult::Text { text }) if text == "主动回忆。"));
            assert!(sessions[1].messages.is_empty());
            let context: ThoughtContext = library
                .db
                .query("SELECT messages, agent_history FROM ONLY $record;")
                .bind(("record", thought_record(&first.thought_id).unwrap()))
                .await
                .unwrap()
                .take::<Option<ThoughtContext>>(0)
                .unwrap()
                .unwrap();
            assert_eq!(context.history().unwrap(), history);
            library.delete_thought(&first.thought_id).await.unwrap();
            let sessions = library.list_thoughts().await.unwrap();
            assert_eq!(sessions.len(), 1);
            assert_eq!(sessions[0].thought_id, second.thought_id);
            library.shutdown().await.unwrap();
        });
    }

    #[test]
    #[ignore = "calls Gemini with a configured API key"]
    fn gemini_agent_searches_and_continues_a_persisted_thought() {
        crate::application_runtime().unwrap().block_on(async {
            let root = tempfile::tempdir().unwrap();
            let library = Library::open(root.path(), false).await.unwrap();
            let client = crate::providers::gemini::GeminiClient::new(
                library.resolve_gemini_api_key().await.unwrap(),
            ).unwrap();
            let content = "主动回忆有助于检验理解和巩固记忆。";
            let embedding = client.embed_points(&[content.into()]).await.unwrap().remove(0);
            library.db.query("CREATE point:example SET is_merge = true, status = 'curated', content = $content, embedding = $embedding;")
                .bind(("content", content))
                .bind(("embedding", embedding))
                .await.unwrap().check().unwrap();
            let thought = library.create_thought("怎样学习？").await.unwrap();
            let mut searched = false;
            let mut received_results = false;
            let result = library.chat_thought(&thought.thought_id, "请使用 search_knowledge 查询主动回忆，结合检索结果回答。", None, Some("low"), |event| {
                if matches!(event, ThoughtChatEvent::Searching { .. }) { searched = true; }
                if matches!(event, ThoughtChatEvent::SearchResult { result: ThoughtSearchResult::Matches { points }, .. } if !points.is_empty()) { received_results = true; }
            }).await.unwrap();
            assert!(searched);
            assert!(received_results);
            assert_eq!(result.messages.len(), 2);
            assert!(!result.messages[1].content.is_empty());
            assert!(result.searches[1].iter().any(|search| matches!(&search.result, Some(ThoughtSearchResult::Matches { points }) if !points.is_empty())));
            assert!(!result.messages[1].content.contains("sapere-point:"));
            library.shutdown().await.unwrap();
            drop(library);

            let library = Library::open(root.path(), false).await.unwrap();
            let result = library.chat_thought(&thought.thought_id, "根据刚才的查询结果，举一个具体的学习例子。", None, Some("low"), |_| {}).await.unwrap();
            assert_eq!(result.messages.len(), 4);
            assert!(!result.messages[3].content.is_empty());
            assert!(result.searches[1].iter().any(|search| matches!(&search.result, Some(ThoughtSearchResult::Matches { points }) if !points.is_empty())));
            library.shutdown().await.unwrap();
        });
    }
}

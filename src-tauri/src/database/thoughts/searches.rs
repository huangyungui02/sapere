use rig_core::message::{Message, ToolCall, ToolResult, UserContent};
use serde::Serialize;

use crate::database::PointMessage;

use super::agent::KnowledgeMatch;

pub(super) const SEARCH_TOOL_NAME: &str = "search_knowledge";

#[derive(Clone, Serialize)]
pub(crate) struct ThoughtSearch {
    pub(super) id: String,
    pub(super) query: String,
    pub(super) result: Option<ThoughtSearchResult>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ThoughtSearchResult {
    Matches { points: Vec<KnowledgeMatch> },
    Error { message: String },
    Text { text: String },
}

impl ThoughtSearch {
    pub(super) fn from_call(call: &ToolCall) -> Self {
        Self {
            id: call.id.to_string(),
            query: call
                .function
                .arguments
                .get("query")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            result: None,
        }
    }
}

impl ThoughtSearchResult {
    pub(super) fn from_result(result: &ToolResult) -> Self {
        if !result.is_error
            && let [content] = result.content.as_slice()
            && let Ok(points) = content.deserialize_json::<Vec<KnowledgeMatch>>()
        {
            return Self::Matches { points };
        }
        let text = result
            .content
            .iter()
            .map(|content| content.to_text("图片"))
            .collect::<Vec<_>>()
            .join("\n");
        if result.is_error {
            Self::Error { message: text }
        } else {
            Self::Text { text }
        }
    }
}

pub(super) fn project(history: &[Message], messages: &[PointMessage]) -> Vec<Vec<ThoughtSearch>> {
    let mut searches = vec![Vec::new(); messages.len()];
    let mut assistant_messages = messages
        .iter()
        .enumerate()
        .filter(|(_, msg)| msg.role == "assistant");
    let mut next_assistant = assistant_messages.next();
    let mut pending = Vec::<ThoughtSearch>::new();

    for message in history {
        match message {
            Message::Assistant(assistant) => {
                pending.extend(
                    assistant
                        .tool_calls()
                        .filter(|call| call.function.name == SEARCH_TOOL_NAME)
                        .map(ThoughtSearch::from_call),
                );
                if let Some((index, visible)) = next_assistant
                    && assistant.tool_calls().next().is_none()
                    && assistant.text().trim() == visible.content.trim()
                {
                    searches[index] = std::mem::take(&mut pending);
                    next_assistant = assistant_messages.next();
                }
            }
            Message::User { content } => {
                for item in content {
                    if let UserContent::ToolResult(result) = item
                        && let Some(search) = pending.iter_mut().rev().find(|search| {
                            search.id == result.call.to_string() && search.result.is_none()
                        })
                    {
                        search.result = Some(ThoughtSearchResult::from_result(result));
                    }
                }
            }
            _ => {}
        }
    }
    searches
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::message::{AssistantContent, AssistantMessage, ToolName, ToolResultContent};
    use serde_json::json;

    #[test]
    fn projects_each_search_and_result_into_its_visible_answer() {
        let call = |id, query| {
            AssistantContent::tool_call(
                id,
                ToolName::new(SEARCH_TOOL_NAME).unwrap(),
                json!({"query": query}),
            )
        };
        let first = call("first", "学习");
        let second = call("second", "回忆");
        let third = call("third", "复习");
        let result = first.as_tool_call().unwrap().result(vec![ToolResultContent::json(json!([{
            "point_id": "learn", "content": "主动回忆", "source_kind": "merged",
            "source_id": "learn", "source_title": "合并要点", "source_subtitle": null,
            "source_creator": null, "chapter_number": null, "source_deleted": false, "similarity": 0.8
        }]))]);
        let empty = second
            .as_tool_call()
            .unwrap()
            .result(vec![ToolResultContent::json(json!([]))]);
        let mut error = third
            .as_tool_call()
            .unwrap()
            .result(vec![ToolResultContent::text("查询超时")]);
        error.is_error = true;
        let history = vec![
            Message::user("问题一"),
            Message::Assistant(AssistantMessage::new(vec![first, second])),
            Message::tool_results(vec![result, empty]),
            Message::assistant("回答一"),
            Message::user("问题二"),
            Message::Assistant(AssistantMessage::new(vec![third])),
            Message::tool_results(vec![error]),
            Message::assistant("回答二"),
            Message::user("问题三"),
            Message::assistant("回答三"),
        ];
        let visible: Vec<_> = ["问题一", "回答一", "问题二", "回答二", "问题三", "回答三"]
            .into_iter()
            .enumerate()
            .map(|(index, content)| PointMessage {
                role: if index % 2 == 0 { "user" } else { "assistant" }.into(),
                content: content.into(),
                created_at: index as i64,
            })
            .collect();
        let searches = project(&history, &visible);
        assert_eq!(
            searches[1]
                .iter()
                .map(|search| search.query.as_str())
                .collect::<Vec<_>>(),
            ["学习", "回忆"]
        );
        let Some(ThoughtSearchResult::Matches { points }) = &searches[1][0].result else {
            panic!("expected search results")
        };
        assert_eq!(
            serde_json::to_value(points).unwrap()[0]["content"],
            "主动回忆"
        );
        assert!(
            matches!(&searches[1][1].result, Some(ThoughtSearchResult::Matches { points }) if points.is_empty())
        );
        assert!(
            matches!(&searches[3][0].result, Some(ThoughtSearchResult::Error { message }) if message == "查询超时")
        );
        assert!(
            searches[0].is_empty()
                && searches[2].is_empty()
                && searches[4].is_empty()
                && searches[5].is_empty()
        );
    }
}

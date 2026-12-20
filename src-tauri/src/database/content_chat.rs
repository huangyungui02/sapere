use std::{borrow::Cow, time::Duration};

use serde::Deserialize;
use surrealdb::types::{RecordId, SurrealValue};

use crate::{
    podcast::{TranscriptSegment, format_transcript, xiaoyuzhou},
    providers::gemini::{ChatTurn, GeminiClient},
    youtube,
};

use super::{
    Library, PointChatDelta, PointMessage, database_error,
    points::{MAX_MESSAGE_CHARS, now_millis, resolve_chat_model, resolve_thinking_level},
};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ContentChatSource {
    Chapter { book_id: String, number: u32 },
    Podcast { episode_id: String },
    Video { video_id: String },
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(super) struct ContentContext {
    pub(super) title: String,
    pub(super) parent_title: Option<String>,
    pub(super) summary: Option<String>,
    pub(super) creator: Option<String>,
    pub(super) markdown: Option<String>,
    pub(super) transcript: Option<Vec<TranscriptSegment>>,
    chat_messages: Option<Vec<PointMessage>>,
}

impl ContentContext {
    pub(super) fn chat_instruction(&self, source: &ContentChatSource) -> Option<String> {
        let body = match source {
            ContentChatSource::Chapter { .. } => {
                Cow::Borrowed(self.markdown.as_deref().unwrap_or_default())
            }
            _ => Cow::Owned(format_transcript(
                self.transcript.as_ref().filter(|items| !items.is_empty())?,
            )),
        };
        let parent = self.parent_title.as_deref().unwrap_or_default();
        Some(format!(
            "# Role\n你是 Sapere 的阅读助手。\n\n\
             # Task\n结合参考资料回答用户的问题。\n\n\
             # Context\n- 来源：{parent}\n- 标题：{}\n\n## 参考原文\n{body}",
            self.title
        ))
    }
}

impl Library {
    pub(crate) async fn content_chat_history(
        &self,
        source: &ContentChatSource,
    ) -> Result<Vec<PointMessage>, String> {
        let record = self.content_chat_record(source).await?;
        let lock = self.chat_lock(record.clone()).await;
        let _chat = lock.lock().await;
        let row: Option<ChatHistory> = self
            .db
            .query("SELECT chat_messages FROM ONLY $record;")
            .bind(("record", record))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        Ok(row
            .ok_or("找不到这项资料。")?
            .chat_messages
            .unwrap_or_default())
    }

    pub(crate) async fn chat_with_content(
        &self,
        source: &ContentChatSource,
        message: &str,
        model: Option<&str>,
        thinking_level: Option<&str>,
        mut on_delta: impl FnMut(PointChatDelta) + Send,
    ) -> Result<Vec<PointMessage>, String> {
        let message = message.trim();
        if message.is_empty() {
            return Err("请输入想讨论的问题。".into());
        }
        if message.chars().count() > MAX_MESSAGE_CHARS {
            return Err(format!("输入内容不能超过 {MAX_MESSAGE_CHARS} 字。"));
        }
        let model = resolve_chat_model(model)?;
        let thinking = resolve_thinking_level(model, thinking_level);
        let record = self.content_chat_record(source).await?;
        let lock = self.chat_lock(record.clone()).await;
        let _chat = lock.lock().await;

        let context = self.load_content_context(source, record.clone()).await?;
        let instruction = context
            .chat_instruction(source)
            .ok_or("请先提取文字稿，再开始 AI 对话。")?;

        let mut messages = context.chat_messages.unwrap_or_default();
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
                &instruction,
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

        messages.push(PointMessage {
            role: "user".into(),
            content: message.to_owned(),
            created_at: user_timestamp,
        });
        messages.push(PointMessage {
            role: "assistant".into(),
            content: reply,
            created_at: now_millis(),
        });
        self.save_content_messages(record, messages.clone()).await?;
        Ok(messages)
    }

    pub(super) async fn content_chat_record(
        &self,
        source: &ContentChatSource,
    ) -> Result<RecordId, String> {
        match source {
            ContentChatSource::Chapter { book_id, number } => {
                let ids: Vec<RecordId> = self.db
                    .query("SELECT VALUE id FROM chapter WHERE book = $book AND number = $number LIMIT 1;")
                    .bind(("book", RecordId::new("book", book_id.clone())))
                    .bind(("number", *number))
                    .await
                    .and_then(|mut response| response.take(0))
                    .map_err(database_error)?;
                ids.into_iter()
                    .next()
                    .ok_or_else(|| "找不到这个章节。".into())
            }
            ContentChatSource::Podcast { episode_id } if xiaoyuzhou::is_episode_id(episode_id) => {
                Ok(RecordId::new("episode", episode_id.clone()))
            }
            ContentChatSource::Video { video_id } if youtube::is_video_id(video_id) => {
                Ok(RecordId::new("youtube_video", video_id.clone()))
            }
            _ => Err("无效的资料 ID。".into()),
        }
    }

    pub(super) async fn load_content_context(
        &self,
        source: &ContentChatSource,
        record: RecordId,
    ) -> Result<ContentContext, String> {
        let query = match source {
            ContentChatSource::Chapter { .. } => {
                "SELECT title, book.title AS parent_title, array::join(book.authors ?? [], '、') AS creator, summary, markdown, chat_messages FROM ONLY $record;"
            }
            ContentChatSource::Podcast { .. } => {
                "SELECT title, podcast.title AS parent_title, author ?? podcast.author AS creator, summary, transcript, chat_messages FROM ONLY $record;"
            }
            ContentChatSource::Video { .. } => {
                "SELECT title, channel.name AS parent_title, channel.name AS creator, summary, transcript, chat_messages FROM ONLY $record;"
            }
        };
        let context: Option<ContentContext> = self
            .db
            .query(query)
            .bind(("record", record))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        context.ok_or_else(|| "找不到这项资料。".into())
    }

    async fn save_content_messages(
        &self,
        record: RecordId,
        messages: Vec<PointMessage>,
    ) -> Result<(), String> {
        let updated: Option<RecordId> = self
            .db
            .query("UPDATE ONLY $record SET chat_messages = $messages RETURN VALUE id;")
            .bind(("record", record))
            .bind(("messages", messages))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)?;
        updated
            .map(|_| ())
            .ok_or_else(|| "这项资料已从资料库删除。".into())
    }
}

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChatHistory {
    chat_messages: Option<Vec<PointMessage>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_chat_keeps_separate_history_and_reloads_source_context() {
        crate::application_runtime().unwrap().block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let library = Library::open(directory.path(), false).await.unwrap();
            library.db.query(
                "CREATE book:book SET title = '书名';
                 CREATE chapter:chapter SET book = book:book, number = 2, title = '章节', markdown = '# 章节原文';
                 CREATE podcast:show SET title = '节目';
                 CREATE episode:0123456789abcdef01234567 SET podcast = podcast:show, title = '单集', transcript = [{start_secs: 60, text: '播客原文'}];
                 CREATE youtube_channel:channel SET name = '频道';
                 CREATE youtube_video:M7lc1UVf_VE SET title = '视频', channel = youtube_channel:channel;",
            ).await.unwrap().check().unwrap();

            let chapter = ContentChatSource::Chapter { book_id: "book".into(), number: 2 };
            let podcast = ContentChatSource::Podcast { episode_id: "0123456789abcdef01234567".into() };
            let video = ContentChatSource::Video { video_id: "M7lc1UVf_VE".into() };
            let sources = [&chapter, &podcast, &video];

            let chapter_record = library.content_chat_record(&chapter).await.unwrap();
            let chapter_context = library.load_content_context(&chapter, chapter_record).await.unwrap();
            assert_eq!(chapter_context.parent_title.as_deref(), Some("书名"));
            assert_eq!(chapter_context.markdown.as_deref(), Some("# 章节原文"));

            let podcast_record = library.content_chat_record(&podcast).await.unwrap();
            let podcast_context = library.load_content_context(&podcast, podcast_record).await.unwrap();
            assert_eq!(podcast_context.parent_title.as_deref(), Some("节目"));
            assert_eq!(format_transcript(&podcast_context.transcript.unwrap()), "01:00 播客原文");

            let video_record = library.content_chat_record(&video).await.unwrap();
            let video_context = library.load_content_context(&video, video_record).await.unwrap();
            assert_eq!(video_context.parent_title.as_deref(), Some("频道"));

            let error = library.chat_with_content(&video, "原文讲了什么？", None, None, |_| {}).await.unwrap_err();
            assert_eq!(error, "请先提取文字稿，再开始 AI 对话。");

            for (index, source) in sources.iter().enumerate() {
                assert!(library.content_chat_history(source).await.unwrap().is_empty());
                let record = library.content_chat_record(source).await.unwrap();
                library.save_content_messages(record, vec![PointMessage {
                    role: "user".into(),
                    content: format!("问题 {index}"),
                    created_at: 1,
                }]).await.unwrap();
            }
            library.shutdown().await.unwrap();
            drop(library);

            let library = Library::open(directory.path(), false).await.unwrap();
            for (index, source) in sources.iter().enumerate() {
                let history = library.content_chat_history(source).await.unwrap();
                assert_eq!(history[0].content, format!("问题 {index}"));
            }

            library.shutdown().await.unwrap();
        });
    }
}

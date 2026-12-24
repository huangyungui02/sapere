use std::time::Duration;

use rig_core::message::Message;
use surrealdb::types::{RecordId, SurrealValue};

use crate::{
    db::{Database, database_error},
    points::{MAX_MESSAGE_CHARS, PointChatDelta, PointMessage, now_millis},
    settings,
};

use super::source::{ContentSource, content_record, load_content_context};

pub(super) async fn content_chat_history(
    db: &Database,
    source: &ContentSource,
) -> Result<Vec<PointMessage>, String> {
    let record = content_record(db, source).await?;
    let lock = db.chat_lock(record.clone()).await;
    let _chat = lock.lock().await;
    let row: Option<ChatHistory> = db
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

pub(super) async fn chat_with_content(
    db: &Database,
    source: &ContentSource,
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
    let client = settings::chat_model(db, model, thinking_level).await?;
    let record = content_record(db, source).await?;
    let lock = db.chat_lock(record.clone()).await;
    let _chat = lock.lock().await;

    let context = load_content_context(db, source, record.clone()).await?;
    let instruction = context
        .chat_instruction(source)
        .ok_or("请先提取文字稿，再开始 AI 对话。")?;

    let mut messages = context.chat_messages.unwrap_or_default();
    let mut turns: Vec<_> = messages
        .iter()
        .map(|item| {
            if item.role == "assistant" {
                Message::assistant(item.content.clone())
            } else {
                Message::user(item.content.clone())
            }
        })
        .collect();
    turns.push(Message::user(message));

    let user_timestamp = now_millis();
    let reply = client
        .stream_chat(&instruction, turns, Duration::from_secs(120), |piece| {
            on_delta(PointChatDelta {
                delta: piece.to_owned(),
            })
        })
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
    save_content_messages(db, record, messages.clone()).await?;
    Ok(messages)
}

async fn save_content_messages(
    db: &Database,
    record: RecordId,
    messages: Vec<PointMessage>,
) -> Result<(), String> {
    let updated: Option<RecordId> = db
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

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ChatHistory {
    chat_messages: Option<Vec<PointMessage>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::format_transcript;

    #[test]
    fn content_chat_keeps_separate_history_and_reloads_source_context() {
        crate::application_runtime().unwrap().block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let db = Database::open(directory.path(), false).await.unwrap();
            db.db
                .query(
                    "CREATE book:book SET title = '书名';
                 CREATE chapter:chapter SET book = book:book, number = 2, title = '章节', markdown = '# 章节原文';
                 CREATE podcast:show SET title = '节目';
                 CREATE episode:0123456789abcdef01234567 SET podcast = podcast:show, title = '单集', transcript = [{start_secs: 60, text: '播客原文'}];
                 CREATE youtube_channel:channel SET name = '频道';
                 CREATE youtube_video:M7lc1UVf_VE SET title = '视频', channel = youtube_channel:channel;",
                )
                .await
                .unwrap()
                .check()
                .unwrap();

            let chapter = ContentSource::Chapter {
                book_id: "book".into(),
                number: 2,
            };
            let podcast = ContentSource::Podcast {
                episode_id: "0123456789abcdef01234567".into(),
            };
            let video = ContentSource::Video {
                video_id: "M7lc1UVf_VE".into(),
            };
            let sources = [&chapter, &podcast, &video];

            let chapter_record = content_record(&db, &chapter).await.unwrap();
            let chapter_context = load_content_context(&db, &chapter, chapter_record)
                .await
                .unwrap();
            assert_eq!(chapter_context.parent_title.as_deref(), Some("书名"));
            assert_eq!(chapter_context.markdown.as_deref(), Some("# 章节原文"));

            let podcast_record = content_record(&db, &podcast).await.unwrap();
            let podcast_context = load_content_context(&db, &podcast, podcast_record)
                .await
                .unwrap();
            assert_eq!(podcast_context.parent_title.as_deref(), Some("节目"));
            assert_eq!(
                format_transcript(&podcast_context.transcript.unwrap()),
                "01:00 播客原文"
            );

            let video_record = content_record(&db, &video).await.unwrap();
            let video_context = load_content_context(&db, &video, video_record)
                .await
                .unwrap();
            assert_eq!(video_context.parent_title.as_deref(), Some("频道"));

            let error = chat_with_content(&db, &video, "原文讲了什么？", None, None, |_| {})
                .await
                .unwrap_err();
            assert_eq!(error, "请先提取文字稿，再开始 AI 对话。");

            for (index, source) in sources.iter().enumerate() {
                assert!(content_chat_history(&db, source).await.unwrap().is_empty());
                let record = content_record(&db, source).await.unwrap();
                save_content_messages(
                    &db,
                    record,
                    vec![PointMessage {
                        role: "user".into(),
                        content: format!("问题 {index}"),
                        created_at: 1,
                    }],
                )
                .await
                .unwrap();
            }
            db.shutdown().await.unwrap();
            drop(db);

            let db = Database::open(directory.path(), false).await.unwrap();
            for (index, source) in sources.iter().enumerate() {
                let history = content_chat_history(&db, source).await.unwrap();
                assert_eq!(history[0].content, format!("问题 {index}"));
            }

            db.shutdown().await.unwrap();
        });
    }
}

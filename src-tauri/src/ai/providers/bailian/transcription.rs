use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};

use super::COMPATIBLE_PATH;
use crate::ai::{
    TranscriptionProgress,
    transcription::{ReportProgress, TimedText, Timing},
};

#[derive(Deserialize)]
struct Transcript {
    transcripts: Vec<Track>,
}

#[derive(Deserialize)]
struct Track {
    sentences: Vec<Sentence>,
}

#[derive(Deserialize)]
struct Sentence {
    begin_time: u64,
    end_time: u64,
    text: String,
    #[serde(default)]
    words: Vec<Word>,
}

#[derive(Deserialize)]
struct Word {
    begin_time: u64,
    end_time: u64,
    text: String,
    #[serde(default)]
    punctuation: String,
}

pub(in crate::ai) async fn transcribe(
    api_key: &str,
    base_url: &str,
    model: &str,
    audio_url: &str,
    vocabulary: &[String],
    report: ReportProgress<'_>,
) -> Result<Vec<TimedText>, String> {
    let endpoint = base_url.trim_end_matches(COMPATIBLE_PATH);
    report(TranscriptionProgress::Transcribing);
    let http = Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let hotwords = vocabulary
        .iter()
        .map(|word| (word.clone(), json!(5)))
        .collect::<serde_json::Map<_, _>>();
    let mut request = json!({
        "model": model,
        "input": {"file_urls": [audio_url]},
        "parameters": {
            "keep_dialect": true,
            "special_word_filter": "{\"system_reserved_filter\":false}"
        }
    });
    if !hotwords.is_empty() {
        request["parameters"]["vocabulary"] = Value::Object(hotwords);
    }
    let submitted: Value = http
        .post(format!(
            "{endpoint}/api/v1/services/audio/asr/transcription"
        ))
        .bearer_auth(api_key)
        .header("X-DashScope-Async", "enable")
        .json(&request)
        .send()
        .await
        .map_err(|e| format!("百炼转录提交失败：{e}"))?
        .error_for_status()
        .map_err(|e| format!("百炼转录提交失败：{e}"))?
        .json()
        .await
        .map_err(|e| format!("百炼转录响应异常：{e}"))?;
    let task = submitted["output"]["task_id"]
        .as_str()
        .ok_or("百炼未返回转录任务 ID。")?;
    if !task.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("百炼返回了无效任务 ID。".into());
    }
    let url = tokio::time::timeout(Duration::from_secs(6 * 60 * 60), async {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let response: Value = http
                .get(format!("{endpoint}/api/v1/tasks/{task}"))
                .bearer_auth(api_key)
                .send()
                .await
                .map_err(|e| format!("百炼转录查询失败：{e}"))?
                .error_for_status()
                .map_err(|e| format!("百炼转录查询失败：{e}"))?
                .json()
                .await
                .map_err(|e| format!("百炼转录响应异常：{e}"))?;
            let output = &response["output"];
            match output["task_status"].as_str() {
                Some("PENDING" | "RUNNING") => continue,
                Some("SUCCEEDED") => {
                    let result = &output["results"][0];
                    if result["subtask_status"].as_str() != Some("SUCCEEDED") {
                        return Err(format!(
                            "百炼转录失败：{}",
                            result["message"].as_str().unwrap_or("音频处理失败")
                        ));
                    }
                    return result["transcription_url"]
                        .as_str()
                        .map(str::to_owned)
                        .ok_or("百炼未返回文字稿下载地址。".into());
                }
                _ => {
                    return Err(format!(
                        "百炼转录失败：{}",
                        output["message"].as_str().unwrap_or("任务状态异常")
                    ));
                }
            }
        }
    })
    .await
    .map_err(|_| "百炼转录任务超时。".to_owned())??;
    // The result URL is signed by Bailian. No API credentials are sent to it.
    let transcript: Transcript = http
        .get(url)
        .send()
        .await
        .map_err(|_| "无法下载百炼文字稿。".to_owned())?
        .error_for_status()
        .map_err(|_| "无法下载百炼文字稿。".to_owned())?
        .json()
        .await
        .map_err(|_| "无法解析百炼文字稿。".to_owned())?;
    Ok(transcript.into_timed_text())
}

impl Transcript {
    fn into_timed_text(self) -> Vec<TimedText> {
        let mut sentences = self
            .transcripts
            .into_iter()
            .flat_map(|track| track.sentences)
            .collect::<Vec<_>>();
        sentences.sort_by_key(|sentence| sentence.begin_time);
        let mut text = String::new();
        let mut timings = Vec::new();
        for sentence in sentences {
            let sentence_start = text.len();
            text.push_str(sentence.text.trim_end());
            let sentence_end = text.len();
            text.push(' ');
            // Locate each recognized word within the authoritative sentence text.
            let mut cursor = sentence_start;
            for word in sentence.words {
                let value = word.text.trim();
                if value.is_empty() {
                    continue;
                }
                let Some(offset) = text[cursor..sentence_end].find(value) else {
                    continue;
                };
                let start = cursor + offset;
                let end = start + value.len();
                timings.push(timing(start, end, word.begin_time, word.end_time));
                cursor = end;
                if text[cursor..sentence_end].starts_with(&word.punctuation) {
                    cursor += word.punctuation.len();
                }
            }
            if cursor == sentence_start && sentence_end > sentence_start {
                timings.push(timing(
                    sentence_start,
                    sentence_end,
                    sentence.begin_time,
                    sentence.end_time,
                ));
            }
        }
        vec![TimedText { text, timings }]
    }
}

fn timing(start_index: usize, end_index: usize, begin_ms: u64, end_ms: u64) -> Timing {
    Timing {
        start_index,
        end_index,
        start: begin_ms as f64 / 1000.0,
        end: end_ms as f64 / 1000.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bailian_word_timestamps_and_preserves_sentence_text() {
        let transcript: Transcript = serde_json::from_value(json!({
            "transcripts": [{"sentences": [
                {"begin_time": 1000, "end_time": 26000, "text": "大家好。", "words": [
                    {"begin_time": 1000, "end_time": 26000, "text": "大家好", "punctuation": "。"}
                ]},
                {"begin_time": 27000, "end_time": 28000, "text": "Hello!", "words": [
                    {"begin_time": 27000, "end_time": 28000, "text": "Hello", "punctuation": "!"}
                ]}
            ]}]
        }))
        .unwrap();
        let segments =
            crate::ai::transcription::segment_transcript(transcript.into_timed_text()).unwrap();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_secs, 1);
        assert_eq!(segments[0].text, "大家好。");
        assert_eq!(segments[1].start_secs, 27);
        assert_eq!(segments[1].text, "Hello!");
    }
}

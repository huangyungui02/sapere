use std::{fs::File, time::Duration};

use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use super::client::http_error;
use crate::ai::{
    AudioFile, TranscriptionProgress,
    transcription::{ReportProgress, TimedText, Timing},
};

const BASE_URL: &str = "https://generativelanguage.googleapis.com";

#[derive(Deserialize)]
struct UploadedFileResponse {
    file: UploadedFile,
}

#[derive(Deserialize)]
struct UploadedFile {
    name: String,
    uri: String,
    #[serde(default)]
    state: String,
    #[serde(rename = "mimeType", default)]
    mime_type: String,
}

pub(in crate::ai) const TRANSCRIPTION_MODEL: &str = "gemini-transcribe-1";

#[derive(Deserialize)]
struct Interaction {
    id: String,
    status: String,
    #[serde(default)]
    steps: Vec<InteractionStep>,
}

#[derive(Deserialize)]
struct InteractionStep {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    content: Vec<InteractionContent>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum InteractionContent {
    Text(TranscribedText),
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct TranscribedText {
    text: String,
    #[serde(default)]
    annotations: Vec<WordInfo>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WordInfo {
    WordInfo {
        start_index: Option<usize>,
        end_index: Option<usize>,
        start_offset: Option<String>,
        end_offset: Option<String>,
    },
    #[serde(other)]
    Other,
}

pub(in crate::ai) async fn transcribe(
    key: String,
    model: &str,
    audio: AudioFile,
    vocabulary: &[String],
    report: ReportProgress<'_>,
) -> Result<Vec<TimedText>, String> {
    let client = TranscriptionClient::new(key)?;
    let AudioFile {
        file,
        mime_type: mime,
        filename,
    } = audio;
    let size = file
        .metadata()
        .map_err(|error| format!("无法读取音频大小：{error}"))?
        .len();
    report(TranscriptionProgress::Uploading);
    let uploaded = client.upload_file(file, size, mime, &filename).await?;
    let name = uploaded.name.clone();
    let result = async {
        let active = client.wait_file_active(uploaded).await?;
        report(TranscriptionProgress::Transcribing);
        let texts = client
            .transcribe_file(model, &active, mime, vocabulary)
            .await?;
        Ok(texts
            .into_iter()
            .map(TranscribedText::into_timed_text)
            .collect())
    }
    .await;
    client.delete_file(&name).await;
    result
}

impl TranscribedText {
    fn into_timed_text(self) -> TimedText {
        let timings = self
            .annotations
            .into_iter()
            .filter_map(|annotation| {
                let WordInfo::WordInfo {
                    start_index: Some(start_index),
                    end_index: Some(end_index),
                    start_offset: Some(start),
                    end_offset: Some(end),
                } = annotation
                else {
                    return None;
                };
                Some(Timing {
                    start_index,
                    end_index,
                    start: start.strip_suffix('s')?.parse().ok()?,
                    end: end.strip_suffix('s')?.parse().ok()?,
                })
            })
            .collect();
        TimedText {
            text: self.text,
            timings,
        }
    }
}

struct TranscriptionClient {
    http: Client,
    api_key: String,
}

impl TranscriptionClient {
    fn new(api_key: String) -> Result<Self, String> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|error| format!("无法初始化 Gemini 转录客户端：{error}"))?;
        Ok(Self { http, api_key })
    }

    async fn upload_file(
        &self,
        file: File,
        size_bytes: u64,
        mime_type: &str,
        display_name: &str,
    ) -> Result<UploadedFile, String> {
        let init = self
            .http
            .post(format!("{BASE_URL}/upload/v1beta/files"))
            .header("x-goog-api-key", &self.api_key)
            .header("X-Goog-Upload-Protocol", "resumable")
            .header("X-Goog-Upload-Command", "start")
            .header(
                "X-Goog-Upload-Header-Content-Length",
                size_bytes.to_string(),
            )
            .header("X-Goog-Upload-Header-Content-Type", mime_type)
            .header("Content-Type", "application/json")
            .body(json!({ "file": { "display_name": display_name } }).to_string())
            .send()
            .await
            .map_err(|_| "无法连接到 Gemini 上传音频。请检查网络后重试。".to_owned())?;
        let status = init.status();
        if !status.is_success() {
            return Err(http_error(status, "音频上传初始化"));
        }
        let upload_url = init
            .headers()
            .get("x-goog-upload-url")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| "Gemini 未返回音频上传地址。".to_owned())?;

        let tokio_file = tokio::fs::File::from_std(file);
        let upload = self
            .http
            .post(upload_url)
            .header("Content-Length", size_bytes.to_string())
            .header("X-Goog-Upload-Offset", "0")
            .header("X-Goog-Upload-Command", "upload, finalize")
            .timeout(Duration::from_secs(3600))
            .body(reqwest::Body::from(tokio_file))
            .send()
            .await
            .map_err(|_| "上传音频到 Gemini 时连接中断。".to_owned())?;
        let status = upload.status();
        let body = upload
            .text()
            .await
            .map_err(|_| "读取 Gemini 上传响应失败。".to_owned())?;
        if !status.is_success() {
            return Err(http_error(status, "音频上传"));
        }
        if let Ok(wrapped) = serde_json::from_str::<UploadedFileResponse>(&body) {
            Ok(wrapped.file)
        } else {
            serde_json::from_str::<UploadedFile>(&body)
                .map_err(|_| "Gemini 返回了无法解析的上传响应。".to_owned())
        }
    }

    async fn wait_file_active(&self, mut file: UploadedFile) -> Result<UploadedFile, String> {
        for _ in 0..150 {
            if file.state == "ACTIVE" || file.state.is_empty() {
                return Ok(file);
            }
            if file.state == "FAILED" {
                return Err("Gemini 处理音频失败。".into());
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            let resp = self
                .http
                .get(format!("{BASE_URL}/v1beta/{}", file.name))
                .header("x-goog-api-key", &self.api_key)
                .send()
                .await
                .map_err(|_| "查询 Gemini 音频状态时连接中断。".to_owned())?;
            if !resp.status().is_success() {
                return Err(http_error(resp.status(), "音频状态查询"));
            }
            let body = resp
                .text()
                .await
                .map_err(|_| "读取 Gemini 音频状态失败。".to_owned())?;
            file = serde_json::from_str::<UploadedFile>(&body)
                .map_err(|_| "Gemini 返回了无效的文件状态。".to_owned())?;
        }
        Err("Gemini 处理音频超时。".into())
    }

    async fn delete_file(&self, name: &str) {
        let _ = self
            .http
            .delete(format!("{BASE_URL}/v1beta/{name}"))
            .timeout(Duration::from_secs(15))
            .header("x-goog-api-key", &self.api_key)
            .send()
            .await;
    }

    async fn transcribe_file(
        &self,
        model: &str,
        file: &UploadedFile,
        mime_type: &str,
        vocabulary: &[String],
    ) -> Result<Vec<TranscribedText>, String> {
        let mime_type = if file.mime_type.is_empty() {
            mime_type
        } else {
            file.mime_type.as_str()
        };
        let mut config = json!({
            "mode": {
                "type": "verbatim",
                "timestamp_granularities": ["word"],
            },
        });
        if !vocabulary.is_empty() {
            config["custom_vocabulary"] = json!(vocabulary);
        }
        let payload = json!({
            "model": model,
            "input": [{
                "type": "audio",
                "uri": file.uri,
                "mime_type": mime_type,
            }],
            "background": true,
            "generation_config": {
                "transcription_config": config,
            },
        });
        let response = self
            .http
            .post(format!("{BASE_URL}/v1beta/interactions"))
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(payload.to_string())
            .send()
            .await
            .map_err(|_| "无法提交 Gemini 音频转录任务。请检查网络后重试。".to_owned())?;
        let mut interaction = read_interaction(response).await?;
        let id = interaction
            .id
            .strip_prefix("interactions/")
            .unwrap_or(&interaction.id);
        let url = format!("{BASE_URL}/v1beta/interactions/{id}");
        let mut consecutive_failures = 0;
        loop {
            match interaction.status.as_str() {
                "completed" => {
                    let texts = interaction
                        .steps
                        .into_iter()
                        .filter(|step| step.kind == "model_output")
                        .flat_map(|step| step.content)
                        .filter_map(|content| match content {
                            InteractionContent::Text(text) => Some(text),
                            InteractionContent::Other => None,
                        })
                        .collect();
                    // Background execution stores the interaction remotely until it expires.
                    let _ = self
                        .http
                        .delete(&url)
                        .header("x-goog-api-key", &self.api_key)
                        .timeout(Duration::from_secs(15))
                        .send()
                        .await;
                    return Ok(texts);
                }
                "in_progress" | "queued" | "pending" => {}
                status => return Err(format!("Gemini 音频转录未完成（{status}）。")),
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
            let response = self
                .http
                .get(&url)
                .header("x-goog-api-key", &self.api_key)
                .timeout(Duration::from_secs(60))
                .send()
                .await;
            match response {
                Ok(response) if response.status().is_success() => {
                    interaction = read_interaction(response).await?;
                    consecutive_failures = 0;
                }
                Ok(response)
                    if !matches!(response.status().as_u16(), 429 | 500 | 502 | 503 | 504) =>
                {
                    return Err(http_error(response.status(), "查询音频转录任务"));
                }
                _ => {
                    consecutive_failures += 1;
                    if consecutive_failures >= 5 {
                        return Err("无法查询 Gemini 音频转录任务。请检查网络后重试。".into());
                    }
                }
            }
        }
    }
}

async fn read_interaction(response: reqwest::Response) -> Result<Interaction, String> {
    if !response.status().is_success() {
        return Err(http_error(response.status(), "音频转录"));
    }
    let body = response
        .text()
        .await
        .map_err(|_| "读取 Gemini 音频转录响应失败。".to_owned())?;
    serde_json::from_str(&body).map_err(|_| "Gemini 返回了无效的音频转录结果。".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ai::transcription::segment_transcript, transcript::TranscriptSegment};

    #[test]
    fn groups_utf8_word_offsets_and_preserves_text() {
        let content: TranscribedText = serde_json::from_value(serde_json::json!({
            "text": "大家好。 Hello world！ 接下来。 最后。",
            "annotations": [
                {"type":"word_info","start_index":0,"end_index":12,"start_offset":"0.240s","end_offset":"25.0s"},
                {"type":"word_info","start_index":13,"end_index":18,"start_offset":"26.0s","end_offset":"27.0s"},
                {"type":"word_info","start_index":19,"end_index":27,"start_offset":"27.0s","end_offset":"37.0s"},
                {"type":"word_info","start_index":28,"end_index":40,"start_offset":"40.0s","end_offset":"52.0s"},
                {"type":"word_info","start_index":41,"end_index":50,"start_offset":"55.0s","end_offset":"57.0s"}
            ]
        })).unwrap();
        assert_eq!(
            segment_transcript(vec![content.into_timed_text()]).unwrap(),
            vec![
                TranscriptSegment {
                    start_secs: 0,
                    text: "大家好。".into()
                },
                TranscriptSegment {
                    start_secs: 26,
                    text: "Hello world！".into()
                },
                TranscriptSegment {
                    start_secs: 40,
                    text: "接下来。".into()
                },
                TranscriptSegment {
                    start_secs: 55,
                    text: "最后。".into()
                },
            ]
        );
    }
}

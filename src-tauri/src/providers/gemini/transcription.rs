use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use super::client::{BASE_URL, GeminiClient, UploadedFile, http_error};

const TRANSCRIBE_MODEL: &str = "gemini-transcribe-1";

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
pub(crate) struct TranscribedText {
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) annotations: Vec<WordInfo>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum WordInfo {
    WordInfo {
        start_index: Option<usize>,
        end_index: Option<usize>,
        start_offset: Option<String>,
        end_offset: Option<String>,
    },
    #[serde(other)]
    Other,
}

impl GeminiClient {
    pub(crate) async fn transcribe_file(
        &self,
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
            "model": TRANSCRIBE_MODEL,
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
            .map_err(|_| "无法提交 Gemini 播客转录任务。请检查网络后重试。".to_owned())?;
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
                status => return Err(format!("Gemini 播客转录未完成（{status}）。")),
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
                    return Err(http_error(response.status(), "查询播客转录任务"));
                }
                _ => {
                    consecutive_failures += 1;
                    if consecutive_failures >= 5 {
                        return Err("无法查询 Gemini 播客转录任务。请检查网络后重试。".into());
                    }
                }
            }
        }
    }
}

async fn read_interaction(response: reqwest::Response) -> Result<Interaction, String> {
    if !response.status().is_success() {
        return Err(http_error(response.status(), "播客转录"));
    }
    let body = response
        .text()
        .await
        .map_err(|_| "读取 Gemini 播客转录响应失败。".to_owned())?;
    serde_json::from_str(&body).map_err(|_| "Gemini 返回了无效的播客转录结果。".to_owned())
}

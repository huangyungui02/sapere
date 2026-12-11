use std::{fs::File, time::Duration};

use reqwest::{Client, StatusCode};
use schemars::JsonSchema;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

const BASE_URL: &str = "https://generativelanguage.googleapis.com";

#[derive(Clone, Copy)]
pub(crate) enum ThinkingLevel {
    Minimal,
    Low,
}

impl ThinkingLevel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "MINIMAL",
            Self::Low => "LOW",
        }
    }
}

#[derive(Deserialize)]
struct UploadedFileResponse {
    file: UploadedFile,
}

#[derive(Deserialize)]
pub(crate) struct UploadedFile {
    pub(crate) name: String,
    pub(crate) uri: String,
    #[serde(default)]
    pub(crate) state: String,
    #[serde(rename = "mimeType", default)]
    pub(crate) mime_type: String,
}

#[derive(Clone)]
pub(crate) struct GeminiClient {
    http: Client,
    api_key: String,
}

pub(crate) fn env_api_key() -> Option<String> {
    std::env::var("GEMINI_API_KEY")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

impl GeminiClient {
    pub(crate) fn new(api_key: String) -> Result<Self, String> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|error| format!("无法初始化 Gemini 客户端：{error}"))?;
        Ok(Self { http, api_key })
    }

    pub(crate) async fn generate_json<T: DeserializeOwned + JsonSchema>(
        &self,
        model: &str,
        system_instruction: &str,
        user_text: &str,
        thinking: ThinkingLevel,
        timeout: Duration,
    ) -> Result<T, String> {
        let mut schema = serde_json::to_value(schemars::schema_for!(T))
            .map_err(|error| format!("无法生成 JSON Schema：{error}"))?;
        if let Some(obj) = schema.as_object_mut() {
            obj.remove("$schema");
        }

        let payload = json!({
            "systemInstruction": {
                "parts": [{ "text": system_instruction }]
            },
            "contents": [{
                "role": "user",
                "parts": [{ "text": user_text }]
            }],
            "generationConfig": {
                "responseMimeType": "application/json",
                "responseJsonSchema": schema,
                "thinkingConfig": {
                    "thinkingLevel": thinking.as_str()
                }
            }
        })
        .to_string();

        let url = format!("{BASE_URL}/v1beta/models/{model}:generateContent");
        let resp = tokio::time::timeout(
            timeout,
            self.http
                .post(&url)
                .header("x-goog-api-key", &self.api_key)
                .header("Content-Type", "application/json")
                .body(payload)
                .send(),
        )
        .await
        .map_err(|_| "Gemini 请求超时。".to_owned())?
        .map_err(|_| "无法连接到 Gemini。请检查网络后重试。".to_owned())?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|_| "读取 Gemini 响应失败。".to_owned())?;
        if !status.is_success() {
            return Err(http_error(status, "请求"));
        }

        let text = parse_generate_content(&body, true)?;
        serde_json::from_str(&text).map_err(|_| "Gemini 返回了无效的提炼结果。".to_owned())
    }

    pub(crate) async fn upload_file(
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
            .header("X-Goog-Upload-Header-Content-Length", size_bytes.to_string())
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
            .body(reqwest::Body::from(tokio_file))
            .send()
            .await
            .map_err(|_| "上传播客切片到 Gemini 时连接中断。".to_owned())?;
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

    pub(crate) async fn wait_file_active(
        &self,
        mut file: UploadedFile,
    ) -> Result<UploadedFile, String> {
        for _ in 0..30 {
            if file.state == "ACTIVE" || file.state.is_empty() {
                return Ok(file);
            }
            if file.state == "FAILED" {
                return Err("Gemini 处理播客音频切片失败。".into());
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
        Err("Gemini 处理音频切片超时。".into())
    }

    pub(crate) async fn generate_json_from_file<T: DeserializeOwned + JsonSchema>(
        &self,
        model: &str,
        file: &UploadedFile,
        fallback_mime: &str,
        prompt: &str,
        thinking: ThinkingLevel,
    ) -> Result<T, String> {
        let mut schema = serde_json::to_value(schemars::schema_for!(T))
            .map_err(|error| format!("无法生成 JSON Schema：{error}"))?;
        if let Some(obj) = schema.as_object_mut() {
            obj.remove("$schema");
        }
        let mime = if file.mime_type.is_empty() {
            fallback_mime
        } else {
            file.mime_type.as_str()
        };
        let payload = json!({
            "contents": [{
                "role": "user",
                "parts": [
                    {
                        "fileData": {
                            "fileUri": file.uri,
                            "mimeType": mime,
                        }
                    },
                    {
                        "text": prompt
                    }
                ]
            }],
            "generationConfig": {
                "temperature": 0.0,
                "responseMimeType": "application/json",
                "responseJsonSchema": schema,
                "thinkingConfig": {
                    "thinkingLevel": thinking.as_str()
                }
            }
        })
        .to_string();

        let url = format!("{BASE_URL}/v1beta/models/{model}:generateContent");
        let mut last_error = String::new();
        for attempt in 0..4u32 {
            let response = self
                .http
                .post(&url)
                .header("x-goog-api-key", &self.api_key)
                .header("Content-Type", "application/json")
                .body(payload.clone())
                .send()
                .await;
            match response {
                Ok(resp) => {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    if status.is_success() {
                        let text = parse_generate_content(&body, true)?;
                        return serde_json::from_str(&text)
                            .map_err(|_| "Gemini 返回了无效的转录结果。".to_owned());
                    }
                    last_error = http_error(status, "播客转录");
                    if matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504) && attempt < 3 {
                        tokio::time::sleep(Duration::from_secs(2u64.pow(attempt + 1))).await;
                        continue;
                    }
                    return Err(last_error);
                }
                Err(_) => {
                    last_error = "无法连接到 Gemini。请检查网络后重试。".to_owned();
                    if attempt < 3 {
                        tokio::time::sleep(Duration::from_secs(2u64.pow(attempt + 1))).await;
                        continue;
                    }
                }
            }
        }
        Err(last_error)
    }

    pub(crate) async fn delete_file(&self, name: &str) {
        let _ = self
            .http
            .delete(format!("{BASE_URL}/v1beta/{name}"))
            .header("x-goog-api-key", &self.api_key)
            .send()
            .await;
    }
}

fn parse_generate_content(body: &str, require_stop: bool) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|_| "Gemini 返回了无效的响应。".to_owned())?;
    let candidate = value
        .pointer("/candidates/0")
        .ok_or_else(|| "Gemini 未返回内容。".to_owned())?;
    if require_stop
        && candidate.get("finishReason").and_then(Value::as_str) != Some("STOP")
    {
        return Err("Gemini 未能完整返回结果。".into());
    }
    let parts = candidate
        .pointer("/content/parts")
        .and_then(Value::as_array)
        .ok_or_else(|| "Gemini 未返回内容。".to_owned())?;
    let mut text = String::new();
    for part in parts {
        if part.get("thought").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(piece) = part.get("text").and_then(Value::as_str) {
            text.push_str(piece);
        }
    }
    Ok(text.trim().to_owned())
}

fn http_error(status: StatusCode, action: &str) -> String {
    match status.as_u16() {
        401 | 403 => "Gemini 拒绝了 API 凭据。请检查设置中的 Gemini API Key 及其权限。".into(),
        429 => "Gemini 请求达到速率或配额限制（HTTP 429）。请稍后重试。".into(),
        code => format!("Gemini {action}失败（HTTP {code}）。"),
    }
}

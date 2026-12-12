use std::{fs::File, time::Duration};

use reqwest::{Client, StatusCode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

const BASE_URL: &str = "https://generativelanguage.googleapis.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ThinkingLevel {
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
}

impl ThinkingLevel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "MINIMAL",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Xhigh => "XHIGH",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "minimal" => Some(Self::Minimal),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "xhigh" => Some(Self::Xhigh),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct GeminiModelInfo {
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) thinking_levels: Vec<ThinkingLevel>,
    pub(crate) default_thinking: Option<ThinkingLevel>,
}

#[derive(Deserialize)]
struct ListModelsResponse {
    #[serde(default)]
    models: Vec<RawModel>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct RawModel {
    name: String,
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(rename = "supportedGenerationMethods", default)]
    supported_generation_methods: Vec<String>,
}

pub(crate) fn thinking_levels_for_model(
    model_id: &str,
) -> (Vec<ThinkingLevel>, Option<ThinkingLevel>) {
    let id = model_id.trim().to_ascii_lowercase();
    if id.starts_with("gemini-4-neon") || id.starts_with("gemini-4-hydrogen") {
        return (
            vec![
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
                ThinkingLevel::Xhigh,
            ],
            Some(ThinkingLevel::Low),
        );
    }
    if id.starts_with("gemini-4-") {
        return (
            vec![ThinkingLevel::Low, ThinkingLevel::Medium, ThinkingLevel::High],
            Some(ThinkingLevel::Low),
        );
    }
    if id.starts_with("gemini-3.8-")
        || id.starts_with("gemini-3.1-pro")
        || id.starts_with("gemini-3-pro")
    {
        return (
            vec![ThinkingLevel::Low, ThinkingLevel::Medium, ThinkingLevel::High],
            Some(ThinkingLevel::Low),
        );
    }
    if id.starts_with("gemini-3") {
        return (
            vec![
                ThinkingLevel::Minimal,
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
            ],
            Some(ThinkingLevel::Low),
        );
    }
    if id.starts_with("gemini-2.5-") {
        return (
            vec![ThinkingLevel::Low, ThinkingLevel::Medium, ThinkingLevel::High],
            Some(ThinkingLevel::Low),
        );
    }
    (Vec::new(), None)
}

pub(crate) fn fallback_models() -> Vec<GeminiModelInfo> {
    [
        ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
        ("gemini-4-neon", "Gemini 4 Neon"),
        ("gemini-3-flash-preview", "Gemini 3 Flash"),
    ]
    .into_iter()
    .map(|(id, display_name)| {
        let (thinking_levels, default_thinking) = thinking_levels_for_model(id);
        GeminiModelInfo {
            id: id.to_owned(),
            display_name: display_name.to_owned(),
            thinking_levels,
            default_thinking,
        }
    })
    .collect()
}

fn is_chat_model(id: &str, display_name: &str, methods: &[String]) -> bool {
    if !methods.iter().any(|method| method == "generateContent") {
        return false;
    }
    let lower_id = id.to_ascii_lowercase();
    let lower_name = display_name.to_ascii_lowercase();
    if !lower_id.starts_with("gemini-") {
        return false;
    }
    const EXCLUDED: &[&str] = &[
        "banana",
        "transcribe",
        "omni",
        "customtools",
        "custom-tools",
        "custom tools",
        "latest",
        "embedding",
        "tts",
        "image",
        "audio",
        "live",
        "robotics",
        "computer-use",
        "deep-research",
        "vision",
        "aqa",
        "exp-",
    ];
    if EXCLUDED
        .iter()
        .any(|needle| lower_id.contains(needle) || lower_name.contains(needle))
    {
        return false;
    }
    // Exclude pinned numeric revision suffixes like -001, -002, or date-stamped snapshots.
    if lower_id
        .rsplit('-')
        .next()
        .is_some_and(|suffix| suffix.len() >= 3 && suffix.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    true
}

fn parse_minor_version(id: &str, prefix: &str) -> (u32, u32, bool) {
    let rest = id.strip_prefix(prefix).unwrap_or_default();
    let version_part = rest.split('-').next().unwrap_or_default();
    let (major, minor) = match version_part.split_once('.') {
        Some((maj, min)) => (
            maj.parse::<u32>().unwrap_or(0),
            min.parse::<u32>().unwrap_or(0),
        ),
        None => (version_part.parse::<u32>().unwrap_or(0), 0),
    };
    let is_stable = !id.contains("preview");
    (major, minor, is_stable)
}

fn curate_models(mut models: Vec<GeminiModelInfo>) -> Vec<GeminiModelInfo> {
    models.sort_by(|a, b| model_sort_key(&a.id).cmp(&model_sort_key(&b.id)));
    models.dedup_by(|a, b| a.id == b.id);

    let mut curated: Vec<GeminiModelInfo> = models
        .iter()
        .filter(|m| {
            let id = m.id.to_ascii_lowercase();
            id.starts_with("gemini-3")
                || id.starts_with("gemini-4-")
                || id.starts_with("gemini-5-")
        })
        .cloned()
        .collect();

    if curated.is_empty() {
        curated = models
            .into_iter()
            .filter(|m| m.id.to_ascii_lowercase().starts_with("gemini-2.5-"))
            .collect();
    }

    curated.sort_by(|a, b| model_sort_key(&a.id).cmp(&model_sort_key(&b.id)));
    curated.dedup_by(|a, b| a.id == b.id);
    curated
}

fn model_sort_key(id: &str) -> (u8, std::cmp::Reverse<(u32, u32, bool)>, String) {
    let lower = id.to_ascii_lowercase();
    let tier = if lower == "gemini-4-hydrogen" {
        0
    } else if lower == "gemini-4-neon" {
        1
    } else if lower.starts_with("gemini-5-") {
        0
    } else if lower.starts_with("gemini-4-") {
        2
    } else if lower.starts_with("gemini-3") {
        3
    } else if lower.starts_with("gemini-2.5") {
        4
    } else {
        5
    };
    let version = parse_minor_version(&lower, "gemini-");
    (tier, std::cmp::Reverse(version), lower)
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

#[derive(Clone, Debug)]
pub(crate) struct ChatTurn {
    pub(crate) role: &'static str,
    pub(crate) text: String,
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

    pub(crate) async fn list_models(&self) -> Result<Vec<GeminiModelInfo>, String> {
        let mut results = Vec::new();
        let mut page_token: Option<String> = None;

        for _ in 0..5 {
            let mut url = format!("{BASE_URL}/v1beta/models?pageSize=200");
            if let Some(token) = page_token.as_deref() {
                url.push_str("&pageToken=");
                url.push_str(
                    &percent_encoding::utf8_percent_encode(
                        token,
                        percent_encoding::NON_ALPHANUMERIC,
                    )
                    .to_string(),
                );
            }

            let resp = tokio::time::timeout(
                Duration::from_secs(15),
                self.http
                    .get(&url)
                    .header("x-goog-api-key", &self.api_key)
                    .send(),
            )
            .await
            .map_err(|_| "获取 Gemini 模型列表超时。".to_owned())?
            .map_err(|_| "无法连接到 Gemini 获取模型列表。".to_owned())?;

            let status = resp.status();
            let body = resp
                .text()
                .await
                .map_err(|_| "读取 Gemini 模型列表失败。".to_owned())?;
            if !status.is_success() {
                return Err(http_error(status, "获取模型列表"));
            }

            let page: ListModelsResponse = serde_json::from_str(&body)
                .map_err(|_| "Gemini 返回了无效的模型列表。".to_owned())?;
            for raw in page.models {
                let id = raw.name.strip_prefix("models/").unwrap_or(&raw.name).trim();
                let display_name = if raw.display_name.trim().is_empty() {
                    id.to_owned()
                } else {
                    raw.display_name.trim().to_owned()
                };
                if id.is_empty()
                    || !is_chat_model(id, &display_name, &raw.supported_generation_methods)
                {
                    continue;
                }
                let (thinking_levels, default_thinking) = thinking_levels_for_model(id);
                results.push(GeminiModelInfo {
                    id: id.to_owned(),
                    display_name,
                    thinking_levels,
                    default_thinking,
                });
            }

            match page.next_page_token.filter(|token| !token.is_empty()) {
                Some(token) => page_token = Some(token),
                None => break,
            }
        }

        Ok(curate_models(results))
    }

    pub(crate) async fn stream_chat<F>(
        &self,
        model: &str,
        system_instruction: &str,
        turns: &[ChatTurn],
        thinking: Option<ThinkingLevel>,
        timeout: Duration,
        mut on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str) + Send,
    {
        let contents: Vec<Value> = turns
            .iter()
            .map(|turn| {
                json!({
                    "role": turn.role,
                    "parts": [{ "text": turn.text }]
                })
            })
            .collect();
        let mut body = json!({
            "systemInstruction": {
                "parts": [{ "text": system_instruction }]
            },
            "contents": contents
        });
        if let Some(level) = thinking {
            body["generationConfig"] = json!({
                "thinkingConfig": {
                    "thinkingLevel": level.as_str()
                }
            });
        }
        let payload = body.to_string();

        let url = format!("{BASE_URL}/v1beta/models/{model}:streamGenerateContent?alt=sse");
        let mut resp = tokio::time::timeout(
            timeout,
            self.http
                .post(&url)
                .header("x-goog-api-key", &self.api_key)
                .header("Content-Type", "application/json")
                .body(payload)
                .send(),
        )
        .await
        .map_err(|_| "Gemini 对话请求超时。".to_owned())?
        .map_err(|_| "无法连接到 Gemini。请检查网络后重试。".to_owned())?;

        let status = resp.status();
        if !status.is_success() {
            let _ = resp.text().await;
            return Err(http_error(status, "对话"));
        }

        let mut raw_buf = Vec::new();
        let mut full_text = String::new();
        let mut finish_reason: Option<String> = None;

        loop {
            let chunk = tokio::time::timeout(timeout, resp.chunk())
                .await
                .map_err(|_| "Gemini 对话响应超时。".to_owned())?
                .map_err(|_| "读取 Gemini 对话响应失败。".to_owned())?;
            let Some(bytes) = chunk else {
                break;
            };
            raw_buf.extend_from_slice(&bytes);
            while let Some(pos) = raw_buf.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = raw_buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line_bytes);
                process_sse_line(&line, &mut full_text, &mut finish_reason, &mut on_delta)?;
            }
        }
        if !raw_buf.is_empty() {
            let line = String::from_utf8_lossy(&raw_buf);
            process_sse_line(&line, &mut full_text, &mut finish_reason, &mut on_delta)?;
        }

        let trimmed = full_text.trim().to_owned();
        if trimmed.is_empty() {
            if let Some(reason) = finish_reason.as_deref()
                && reason != "STOP"
            {
                return Err(format!("Gemini 未能返回对话内容（{reason}）。"));
            }
            return Err("Gemini 未返回对话内容。".into());
        }
        Ok(trimmed)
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

fn process_sse_line<F>(
    line: &str,
    full_text: &mut String,
    finish_reason: &mut Option<String>,
    on_delta: &mut F,
) -> Result<(), String>
where
    F: FnMut(&str),
{
    let trimmed = line.trim();
    let Some(data) = trimmed.strip_prefix("data:") else {
        return Ok(());
    };
    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        return Ok(());
    }
    let value: Value =
        serde_json::from_str(data).map_err(|_| "Gemini 返回了无效的流式响应。".to_owned())?;
    let Some(candidate) = value.pointer("/candidates/0") else {
        return Ok(());
    };
    if let Some(reason) = candidate.get("finishReason").and_then(Value::as_str) {
        *finish_reason = Some(reason.to_owned());
    }
    let Some(parts) = candidate
        .pointer("/content/parts")
        .and_then(Value::as_array)
    else {
        return Ok(());
    };
    for part in parts {
        if part.get("thought").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(piece) = part.get("text").and_then(Value::as_str)
            && !piece.is_empty()
        {
            full_text.push_str(piece);
            on_delta(piece);
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curates_official_chat_models_and_filters_specialized_variants() {
        let methods = vec!["generateContent".to_owned()];
        let samples = [
            ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
            ("gemini-4-neon", "Gemini 4 Neon"),
            ("gemini-4-carbon", "Gemini 4 Carbon"),
            ("gemini-3-flash-preview", "Gemini 3 Flash Preview"),
            ("gemini-3.1-flash-lite", "Gemini 3.1 Flash Lite"),
            ("gemini-3.1-pro-preview", "Gemini 3.1 Pro Preview"),
            ("gemini-3.1-pro-preview-customtools", "Gemini 3.1 Pro Preview Custom Tools"),
            ("gemini-3.5-flash", "Gemini 3.5 Flash"),
            ("gemini-3.5-transcribe", "Gemini 3.5 Transcribe"),
            ("gemini-3.6-flash", "Gemini 3.6 Flash"),
            ("gemini-3.7-flash", "Gemini 3.7 Flash"),
            ("gemini-3.8-flash", "Gemini 3.8 Flash"),
            ("gemini-2.5-pro", "Gemini 2.5 Pro"),
            ("gemini-flash-latest", "Gemini Flash Latest"),
            ("gemini-2.5-flash-banana", "Nano Banana 2.1"),
            ("gemini-3-omni-flash", "Gemini Omni 1.2 Flash"),
        ];

        let filtered: Vec<GeminiModelInfo> = samples
            .into_iter()
            .filter(|(id, name)| is_chat_model(id, name, &methods))
            .map(|(id, name)| {
                let (thinking_levels, default_thinking) = thinking_levels_for_model(id);
                GeminiModelInfo {
                    id: id.to_owned(),
                    display_name: name.to_owned(),
                    thinking_levels,
                    default_thinking,
                }
            })
            .collect();

        let ids: Vec<String> = curate_models(filtered)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(
            ids,
            vec![
                "gemini-4-hydrogen",
                "gemini-4-neon",
                "gemini-4-carbon",
                "gemini-3.8-flash",
                "gemini-3.7-flash",
                "gemini-3.6-flash",
                "gemini-3.5-flash",
                "gemini-3.1-flash-lite",
                "gemini-3.1-pro-preview",
                "gemini-3-flash-preview",
            ]
        );
    }
}

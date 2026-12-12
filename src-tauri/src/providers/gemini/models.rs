use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{BASE_URL, GeminiClient, http_error};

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
    pub(super) fn as_str(self) -> &'static str {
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

impl GeminiClient {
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
            (
                "gemini-3.1-pro-preview-customtools",
                "Gemini 3.1 Pro Preview Custom Tools",
            ),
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

        let ids: Vec<String> = curate_models(filtered).into_iter().map(|m| m.id).collect();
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

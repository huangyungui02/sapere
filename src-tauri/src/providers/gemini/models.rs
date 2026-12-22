use std::time::Duration;

use rig_core::completion::Effort;
use serde::{Deserialize, Serialize};

use super::client::{DEFAULT_MODEL, DEFAULT_THINKING_LEVEL, GeminiClient, rig_error};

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

impl From<ThinkingLevel> for Effort {
    fn from(level: ThinkingLevel) -> Self {
        match level {
            ThinkingLevel::Minimal => Self::Minimal,
            ThinkingLevel::Low => Self::Low,
            ThinkingLevel::Medium => Self::Medium,
            ThinkingLevel::High => Self::High,
            ThinkingLevel::Xhigh => Self::XHigh,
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

impl GeminiClient {
    pub(crate) async fn list_models(&self) -> Result<Vec<GeminiModelInfo>, String> {
        let models = tokio::time::timeout(Duration::from_secs(15), self.rig.list_models())
            .await
            .map_err(|_| "获取 Gemini 模型列表超时。".to_owned())?
            .map_err(|error| rig_error(error, "获取模型列表"))?;
        // Rig does not expose supportedGenerationMethods; curate chat models by ID and display name.
        let results = models
            .data
            .into_iter()
            .filter_map(|model| {
                let display_name = model.display_name().trim();
                let display_name = if display_name.is_empty() {
                    model.id.clone()
                } else {
                    display_name.to_owned()
                };
                if !is_chat_model(&model.id, &display_name) {
                    return None;
                }
                let (thinking_levels, default_thinking) = thinking_levels_for_model(&model.id);
                Some(GeminiModelInfo {
                    id: model.id,
                    display_name,
                    thinking_levels,
                    default_thinking,
                })
            })
            .collect();
        Ok(curate_models(results))
    }
}

pub(crate) fn thinking_levels_for_model(
    model_id: &str,
) -> (Vec<ThinkingLevel>, Option<ThinkingLevel>) {
    let id = model_id.trim().to_ascii_lowercase();
    if id == "gemini-helium" {
        return (
            vec![
                ThinkingLevel::Minimal,
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
                ThinkingLevel::Xhigh,
            ],
            Some(DEFAULT_THINKING_LEVEL),
        );
    }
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
            vec![
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
            ],
            Some(ThinkingLevel::Low),
        );
    }
    (Vec::new(), None)
}

fn is_chat_model(id: &str, display_name: &str) -> bool {
    is_supported_chat_model(id) && !has_excluded_marker(&display_name.to_ascii_lowercase())
}

pub(crate) fn is_supported_chat_model(id: &str) -> bool {
    if id.len() > 128
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return false;
    }
    let id = id.to_ascii_lowercase();
    if id != "gemini-helium"
        && !id
            .strip_prefix("gemini-4-")
            .is_some_and(|suffix| !suffix.is_empty())
    {
        return false;
    }
    !has_excluded_marker(&id)
        && !id
            .rsplit('-')
            .next()
            .is_some_and(|suffix| suffix.len() >= 3 && suffix.bytes().all(|b| b.is_ascii_digit()))
}

fn has_excluded_marker(value: &str) -> bool {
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
    EXCLUDED.iter().any(|needle| value.contains(needle))
}

fn curate_models(mut models: Vec<GeminiModelInfo>) -> Vec<GeminiModelInfo> {
    models.sort_by_cached_key(|model| model_sort_key(&model.id));
    models.dedup_by(|a, b| a.id == b.id);
    models
}

fn model_sort_key(id: &str) -> (u8, bool, String) {
    let lower = id.to_ascii_lowercase();
    let tier = if lower == DEFAULT_MODEL {
        0
    } else if lower == "gemini-4-hydrogen" {
        1
    } else if lower == "gemini-4-neon" {
        2
    } else {
        3
    };
    (tier, lower.contains("preview"), lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curates_official_chat_models_and_filters_specialized_variants() {
        let samples = [
            ("gemini-4-argon", "Gemini 4 Argon"),
            ("gemini-helium", "Gemini Helium"),
            ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
            ("gemini-4-neon", "Gemini 4 Neon"),
            ("gemini-4-carbon", "Gemini 4 Carbon"),
            ("gemini-4-neon-image", "Gemini 4 Neon Image"),
            ("gemini-4-neon-001", "Gemini 4 Neon 001"),
            ("gemini-4-preview-audio", "Gemini 4 Preview Audio"),
            ("gemini-5-pro", "Gemini 5 Pro"),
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
            .filter(|(id, name)| is_chat_model(id, name))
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

        let curated = curate_models(filtered);
        let helium = &curated[0];
        assert_eq!(
            helium.thinking_levels,
            vec![
                ThinkingLevel::Minimal,
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
                ThinkingLevel::Xhigh,
            ]
        );
        assert_eq!(helium.default_thinking, Some(ThinkingLevel::Minimal));
        let ids: Vec<String> = curated.into_iter().map(|m| m.id).collect();
        assert_eq!(
            ids,
            vec![
                "gemini-helium",
                "gemini-4-hydrogen",
                "gemini-4-neon",
                "gemini-4-argon",
                "gemini-4-carbon",
            ]
        );
    }
}

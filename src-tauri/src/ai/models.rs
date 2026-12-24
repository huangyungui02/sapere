use rig_core::completion::Effort;
use serde::{Deserialize, Serialize};

use super::providers::{bailian, gemini};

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
pub(crate) struct ChatModelInfo {
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) thinking_levels: Vec<ThinkingLevel>,
    pub(crate) default_thinking: Option<ThinkingLevel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
    Gemini,
    Bailian,
}

impl Provider {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "gemini" => Ok(Self::Gemini),
            "bailian" => Ok(Self::Bailian),
            _ => Err("未知的模型服务商。".into()),
        }
    }
}

pub(super) fn text_provider(model: &str) -> Option<Provider> {
    if model.starts_with("gemini-") && gemini::is_supported_chat_model(model) {
        Some(Provider::Gemini)
    } else if bailian::TEXT_MODELS.contains(&model) {
        Some(Provider::Bailian)
    } else {
        None
    }
}

pub(super) fn embedding_provider(model: &str) -> Option<Provider> {
    if model == gemini::EMBEDDING_MODEL {
        Some(Provider::Gemini)
    } else if bailian::EMBEDDING_MODELS.contains(&model) {
        Some(Provider::Bailian)
    } else {
        None
    }
}

pub(super) fn transcription_provider(model: &str) -> Option<Provider> {
    match model {
        gemini::TRANSCRIPTION_MODEL => Some(Provider::Gemini),
        bailian::TRANSCRIPTION_MODEL => Some(Provider::Bailian),
        _ => None,
    }
}

pub(crate) fn embedding_models() -> Vec<String> {
    std::iter::once(gemini::EMBEDDING_MODEL)
        .chain(bailian::EMBEDDING_MODELS.iter().copied())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn transcription_models() -> Vec<String> {
    [gemini::TRANSCRIPTION_MODEL, bailian::TRANSCRIPTION_MODEL]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(super) fn model_info(model: &str) -> ChatModelInfo {
    if model.starts_with("gemini-") {
        let (thinking_levels, default_thinking) = gemini::thinking_levels_for_model(model);
        ChatModelInfo {
            id: model.to_owned(),
            display_name: model.to_owned(),
            thinking_levels,
            default_thinking,
        }
    } else {
        bailian::model_info(model)
    }
}

#[cfg(test)]
pub(crate) fn is_text_model(model: &str) -> bool {
    text_provider(model).is_some()
}

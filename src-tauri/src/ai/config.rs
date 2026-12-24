use std::time::Duration;

use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

use super::{
    ChatModelInfo, EmbeddingModel, Provider, TextModel, ThinkingLevel, models,
    providers::{
        Credentials,
        bailian::{self, COMPATIBLE_PATH},
        gemini,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct ModelPreferences {
    pub(crate) text_model: String,
    pub(crate) text_thinking: String,
    pub(crate) chat_model: String,
    pub(crate) chat_thinking: String,
    pub(crate) embedding_model: String,
    pub(crate) transcription_model: String,
}

impl Default for ModelPreferences {
    fn default() -> Self {
        Self {
            text_model: gemini::DEFAULT_MODEL.into(),
            text_thinking: "minimal".into(),
            chat_model: gemini::DEFAULT_MODEL.into(),
            chat_thinking: "minimal".into(),
            embedding_model: gemini::EMBEDDING_MODEL.into(),
            transcription_model: gemini::TRANSCRIPTION_MODEL.into(),
        }
    }
}

impl ModelPreferences {
    pub(crate) fn validate(&self) -> Result<(), String> {
        for (model, thinking) in [
            (&self.text_model, &self.text_thinking),
            (&self.chat_model, &self.chat_thinking),
        ] {
            if models::text_provider(model).is_none()
                || !ThinkingLevel::parse(thinking)
                    .is_some_and(|level| models::model_info(model).thinking_levels.contains(&level))
            {
                return Err("请选择支持的文本模型和思考程度。".into());
            }
        }
        if models::embedding_provider(&self.embedding_model).is_none()
            || models::transcription_provider(&self.transcription_model).is_none()
        {
            return Err("请选择支持的向量模型和音频转录模型。".into());
        }
        Ok(())
    }
}

#[derive(Clone, Default, Serialize, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct AiConfig {
    gemini_api_key: Option<String>,
    bailian_api_key: Option<String>,
    bailian_base_url: Option<String>,
    bailian_region: Option<String>,
    bailian_workspace_id: Option<String>,
    models: Option<ModelPreferences>,
}

impl AiConfig {
    pub(crate) fn preferences(&self) -> ModelPreferences {
        self.models.clone().unwrap_or_default()
    }
    fn region(&self) -> &str {
        self.bailian_region.as_deref().unwrap_or("beijing")
    }
    pub(crate) fn base_url(&self) -> String {
        self.bailian_base_url
            .clone()
            .unwrap_or_else(|| format!("{}{COMPATIBLE_PATH}", self.legacy_endpoint()))
    }

    fn legacy_endpoint(&self) -> String {
        if let Some(workspace) = &self.bailian_workspace_id {
            let region = match self.region() {
                "singapore" => "ap-southeast-1",
                _ => "cn-beijing",
            };
            return format!("https://{workspace}.{region}.maas.aliyuncs.com");
        }
        match self.region() {
            "singapore" => "https://dashscope-intl.aliyuncs.com",
            _ => "https://dashscope.aliyuncs.com",
        }
        .into()
    }
    pub(crate) fn saved_key(&self, provider: Provider) -> Option<&str> {
        match provider {
            Provider::Gemini => self.gemini_api_key.as_deref(),
            Provider::Bailian => self.bailian_api_key.as_deref(),
        }
    }

    fn key(&self, provider: Provider) -> Option<String> {
        self.saved_key(provider)
            .and_then(normalize_key)
            .or_else(|| Self::env_key(provider))
    }

    pub(crate) fn env_key(provider: Provider) -> Option<String> {
        let variable = match provider {
            Provider::Gemini => "GEMINI_API_KEY",
            Provider::Bailian => "DASHSCOPE_API_KEY",
        };
        std::env::var(variable)
            .ok()
            .and_then(|key| normalize_key(&key))
    }

    pub(crate) fn update_provider(
        &mut self,
        provider: &str,
        api_key: Option<&str>,
        base_url: Option<&str>,
    ) -> Result<(), String> {
        match Provider::parse(provider)? {
            Provider::Gemini => {
                if let Some(key) = api_key {
                    self.gemini_api_key = normalize_key(key);
                }
            }
            Provider::Bailian => {
                if let Some(url) = base_url {
                    self.bailian_base_url = Some(normalize_bailian_base_url(url)?);
                    self.bailian_region = None;
                    self.bailian_workspace_id = None;
                }
                if let Some(key) = api_key {
                    self.bailian_api_key = normalize_key(key);
                }
            }
        }
        Ok(())
    }

    pub(super) fn credentials(&self, provider: Provider) -> Result<Credentials, String> {
        match provider {
            Provider::Gemini => self
                .key(provider)
                .map(Credentials::Gemini)
                .ok_or_else(|| "请先在设置中配置 Gemini API Key。".into()),
            Provider::Bailian => {
                let key = self.key(provider).ok_or("请先在设置中配置百炼 API Key。")?;
                Ok(Credentials::Bailian {
                    key,
                    base_url: self.base_url(),
                })
            }
        }
    }

    pub(crate) fn embedding(&self, model: &str) -> Result<EmbeddingModel, String> {
        let provider = models::embedding_provider(model).ok_or("请选择支持的向量模型。")?;
        Ok(EmbeddingModel::new(model, self.credentials(provider)?))
    }

    fn text(&self, model: &str, thinking: Option<ThinkingLevel>) -> Result<TextModel, String> {
        let provider = models::text_provider(model).ok_or("请选择支持的文本模型。")?;
        Ok(TextModel::new(model, thinking, self.credentials(provider)?))
    }

    pub(crate) fn text_model(&self) -> Result<TextModel, String> {
        let prefs = self.preferences();
        self.text(
            &prefs.text_model,
            ThinkingLevel::parse(&prefs.text_thinking),
        )
    }

    pub(crate) fn text_models(&self) -> Vec<ChatModelInfo> {
        let prefs = self.preferences();
        let mut models = gemini::TEXT_MODELS
            .iter()
            .chain(bailian::TEXT_MODELS)
            .map(|id| models::model_info(id))
            .collect::<Vec<_>>();
        for model in [&prefs.text_model, &prefs.chat_model] {
            if !models.iter().any(|entry| &entry.id == model) {
                models.push(models::model_info(model));
            }
        }
        models
    }

    pub(crate) async fn verify_provider(&self, provider: &str) -> Result<(), String> {
        match Provider::parse(provider)? {
            Provider::Gemini => {
                let key = self
                    .key(Provider::Gemini)
                    .ok_or("请先在设置中配置 Gemini API Key。")?;
                tokio::time::timeout(
                    Duration::from_secs(15),
                    gemini::GeminiClient::new(key).verify(),
                )
                .await
                .map_err(|_| "连接测试超时。".to_owned())?
                .map_err(|error| format!("连接测试失败：{error}"))
            }
            Provider::Bailian => {
                let prefs = self.preferences();
                if let Some(model) = [&prefs.text_model, &prefs.chat_model]
                    .into_iter()
                    .find(|model| models::text_provider(model) == Some(Provider::Bailian))
                {
                    return self
                        .text(model, Some(ThinkingLevel::Minimal))?
                        .verify()
                        .await;
                }
                if models::embedding_provider(&prefs.embedding_model) == Some(Provider::Bailian) {
                    self.embedding(&prefs.embedding_model)?
                        .embed_points(&["Sapere".into()])
                        .await?;
                    return Ok(());
                }
                self.text(bailian::DEFAULT_MODEL, Some(ThinkingLevel::Minimal))?
                    .verify()
                    .await
            }
        }
    }

    pub(crate) fn chat_model(
        &self,
        model: Option<&str>,
        thinking: Option<&str>,
    ) -> Result<TextModel, String> {
        let prefs = self.preferences();
        let model = model.filter(|s| !s.is_empty()).unwrap_or(&prefs.chat_model);
        if models::text_provider(model).is_none() {
            return Err("请选择支持的对话模型。".into());
        }
        let info = models::model_info(model);
        let requested = thinking
            .or_else(|| (model == prefs.chat_model).then_some(prefs.chat_thinking.as_str()));
        let thinking = requested
            .and_then(ThinkingLevel::parse)
            .filter(|level| info.thinking_levels.contains(level))
            .or(info.default_thinking);
        self.text(model, thinking)
    }

    pub(crate) async fn list_chat_models(&self) -> Vec<ChatModelInfo> {
        let mut result = Vec::new();
        if let Some(key) = self.key(Provider::Gemini) {
            result.extend(
                gemini::GeminiClient::new(key)
                    .list_models()
                    .await
                    .unwrap_or_default(),
            );
            if !result.iter().any(|m| m.id == gemini::DEFAULT_MODEL) {
                result.push(models::model_info(gemini::DEFAULT_MODEL));
            }
        }
        if self.key(Provider::Bailian).is_some() {
            result.extend(
                bailian::TEXT_MODELS
                    .iter()
                    .map(|model| models::model_info(model)),
            );
        }
        let prefs = self.preferences();
        if models::text_provider(&prefs.chat_model)
            .and_then(|provider| self.key(provider))
            .is_some()
            && !result.iter().any(|m| m.id == prefs.chat_model)
        {
            result.push(models::model_info(&prefs.chat_model));
        }
        if let Some(index) = result.iter().position(|m| m.id == prefs.chat_model) {
            let mut selected = result.remove(index);
            selected.default_thinking = ThinkingLevel::parse(&prefs.chat_thinking);
            result.insert(0, selected);
        }
        result
    }
}

const DEFAULT_BAILIAN_BASE_URL: &str = "https://dashscope.aliyuncs.com/compatible-mode/v1";

fn normalize_bailian_base_url(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(DEFAULT_BAILIAN_BASE_URL.into());
    }
    let invalid = || {
        "请输入有效的百炼 HTTPS Base URL，例如 https://dashscope.aliyuncs.com/compatible-mode/v1。"
            .to_owned()
    };
    let mut url = reqwest::Url::parse(input).map_err(|_| invalid())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(
            url.path().trim_end_matches('/'),
            "" | COMPATIBLE_PATH | "/api/v1"
        )
    {
        return Err(invalid());
    }
    url.set_path(COMPATIBLE_PATH);
    Ok(url.to_string())
}

fn normalize_key(input: &str) -> Option<String> {
    let trimmed = input.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_bailian_base_urls_and_reads_legacy_settings() {
        assert_eq!(
            normalize_bailian_base_url("").unwrap(),
            DEFAULT_BAILIAN_BASE_URL
        );
        assert_eq!(
            normalize_bailian_base_url("https://dashscope-intl.aliyuncs.com/").unwrap(),
            "https://dashscope-intl.aliyuncs.com/compatible-mode/v1"
        );
        assert_eq!(
            normalize_bailian_base_url("https://dashscope.aliyuncs.com/api/v1").unwrap(),
            DEFAULT_BAILIAN_BASE_URL
        );
        assert!(
            normalize_bailian_base_url("http://dashscope.aliyuncs.com/compatible-mode/v1").is_err()
        );
        assert!(normalize_bailian_base_url("https://dashscope.aliyuncs.com/other").is_err());
        let old = AiConfig {
            bailian_region: Some("singapore".into()),
            bailian_workspace_id: Some("workspace-test".into()),
            ..Default::default()
        };
        assert_eq!(
            old.base_url(),
            "https://workspace-test.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1"
        );
    }
}

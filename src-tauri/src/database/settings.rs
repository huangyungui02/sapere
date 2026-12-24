use serde::{Deserialize, Serialize};
use std::time::Duration;
use surrealdb::types::{RecordId, SurrealValue};

use super::{Library, database_error};
use crate::providers::{
    gemini::{self, ChatModelInfo, GeminiClient, ThinkingLevel},
    models::{self, EmbeddingModel, TextModel},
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
            embedding_model: "gemini-embedding-2".into(),
            transcription_model: "gemini-transcribe-1".into(),
        }
    }
}

impl ModelPreferences {
    fn validate(&self) -> Result<(), String> {
        for (model, thinking) in [
            (&self.text_model, &self.text_thinking),
            (&self.chat_model, &self.chat_thinking),
        ] {
            if !models::is_text_model(model)
                || !ThinkingLevel::parse(thinking)
                    .is_some_and(|level| models::model_info(model).thinking_levels.contains(&level))
            {
                return Err("请选择支持的文本模型和思考程度。".into());
            }
        }
        if !models::EMBEDDING_MODELS.contains(&self.embedding_model.as_str())
            || !models::TRANSCRIPTION_MODELS.contains(&self.transcription_model.as_str())
        {
            return Err("请选择支持的向量模型和音频转录模型。".into());
        }
        Ok(())
    }
}

#[derive(Clone, Default, Serialize, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(super) struct AppSettings {
    gemini_api_key: Option<String>,
    bailian_api_key: Option<String>,
    bailian_base_url: Option<String>,
    bailian_region: Option<String>,
    bailian_workspace_id: Option<String>,
    models: Option<ModelPreferences>,
}

#[derive(Clone, Serialize)]
pub(crate) struct SettingsView {
    pub(crate) has_saved_gemini_api_key: bool,
    pub(crate) masked_gemini_api_key: Option<String>,
    pub(crate) has_env_gemini_api_key: bool,
    pub(crate) has_saved_bailian_api_key: bool,
    pub(crate) masked_bailian_api_key: Option<String>,
    pub(crate) has_env_bailian_api_key: bool,
    pub(crate) bailian_base_url: String,
    pub(crate) text_models: Vec<ChatModelInfo>,
    pub(crate) embedding_models: Vec<String>,
    pub(crate) transcription_models: Vec<String>,
    pub(crate) models: ModelPreferences,
    pub(crate) point_count: usize,
}

impl AppSettings {
    pub(super) fn preferences(&self) -> ModelPreferences {
        self.models.clone().unwrap_or_default()
    }
    fn region(&self) -> &str {
        self.bailian_region.as_deref().unwrap_or("beijing")
    }
    pub(super) fn endpoint(&self) -> String {
        self.base_url().trim_end_matches(COMPATIBLE_PATH).to_owned()
    }
    fn base_url(&self) -> String {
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
    pub(super) fn key(&self, model: &str) -> Result<String, String> {
        if models::is_gemini(model) {
            self.gemini_api_key
                .clone()
                .and_then(|key| normalize_key(&key))
                .or_else(gemini::env_api_key)
                .ok_or_else(|| "请先在设置中配置 Gemini API Key。".into())
        } else {
            self.bailian_api_key
                .clone()
                .and_then(|key| normalize_key(&key))
                .or_else(bailian_env_key)
                .ok_or_else(|| "请先在设置中配置百炼 API Key。".into())
        }
    }
    pub(super) fn embedding(&self, model: &str) -> Result<EmbeddingModel, String> {
        Ok(EmbeddingModel::new(
            model.into(),
            self.key(model)?,
            self.base_url(),
        ))
    }
    fn text(&self, model: &str, thinking: Option<ThinkingLevel>) -> Result<TextModel, String> {
        Ok(TextModel::new(
            model.into(),
            thinking,
            self.key(model)?,
            self.base_url(),
        ))
    }
}

impl Library {
    pub(super) async fn app_settings(&self) -> Result<AppSettings, String> {
        let record: Option<AppSettings> = self
            .db
            .select(RecordId::new("setting", "app"))
            .await
            .map_err(database_error)?;
        Ok(record.unwrap_or_default())
    }

    pub async fn get_settings(&self) -> Result<SettingsView, String> {
        let saved = self.app_settings().await?;
        let counts: Vec<usize> = self
            .db
            .query("SELECT VALUE count() FROM point GROUP ALL;")
            .await
            .and_then(|mut r| r.take(0))
            .map_err(database_error)?;
        let preferences = saved.preferences();
        let mut text_models = [gemini::DEFAULT_MODEL, "gemini-4-hydrogen", "gemini-4-neon"]
            .into_iter()
            .chain(models::BAILIAN_TEXT_MODELS.iter().copied())
            .map(models::model_info)
            .collect::<Vec<_>>();
        for model in [&preferences.text_model, &preferences.chat_model] {
            if !text_models.iter().any(|entry| &entry.id == model) {
                text_models.push(models::model_info(model));
            }
        }
        Ok(SettingsView {
            has_saved_gemini_api_key: saved.gemini_api_key.is_some(),
            masked_gemini_api_key: saved.gemini_api_key.as_deref().map(mask_api_key),
            has_env_gemini_api_key: gemini::env_api_key().is_some(),
            has_saved_bailian_api_key: saved.bailian_api_key.is_some(),
            masked_bailian_api_key: saved.bailian_api_key.as_deref().map(mask_api_key),
            has_env_bailian_api_key: bailian_env_key().is_some(),
            bailian_base_url: saved.base_url(),
            text_models,
            embedding_models: models::EMBEDDING_MODELS
                .iter()
                .map(|id| id.to_string())
                .collect(),
            transcription_models: models::TRANSCRIPTION_MODELS
                .iter()
                .map(|id| id.to_string())
                .collect(),
            models: preferences,
            point_count: counts.first().copied().unwrap_or(0),
        })
    }

    pub(crate) async fn save_provider(
        &self,
        provider: &str,
        api_key: Option<&str>,
        base_url: Option<&str>,
    ) -> Result<SettingsView, String> {
        let _settings = self
            .settings_write
            .try_lock()
            .map_err(|_| "正在保存模型设置。")?;
        let mut settings = self.app_settings().await?;
        match provider {
            "gemini" => {
                if let Some(key) = api_key {
                    settings.gemini_api_key = normalize_key(key);
                }
            }
            "bailian" => {
                if let Some(key) = api_key {
                    settings.bailian_api_key = normalize_key(key);
                }
                if let Some(base_url) = base_url {
                    settings.bailian_base_url = Some(normalize_bailian_base_url(base_url)?);
                    settings.bailian_region = None;
                    settings.bailian_workspace_id = None;
                }
            }
            _ => return Err("未知的模型服务商。".into()),
        }
        let _: Option<AppSettings> = self
            .db
            .upsert(RecordId::new("setting", "app"))
            .content(settings)
            .await
            .map_err(database_error)?;
        self.get_settings().await
    }

    pub(crate) async fn verify_provider(&self, provider: &str) -> Result<(), String> {
        let settings = self.app_settings().await?;
        let result = match provider {
            "gemini" => {
                tokio::time::timeout(
                    Duration::from_secs(15),
                    rig_core::providers::gemini::Gemini::new(settings.key("gemini-helium")?)
                        .verify(),
                )
                .await
            }
            "bailian" => {
                let prefs = settings.preferences();
                if let Some(model) = [&prefs.text_model, &prefs.chat_model]
                    .into_iter()
                    .find(|model| !models::is_gemini(model))
                {
                    return settings
                        .text(model, Some(ThinkingLevel::Minimal))?
                        .verify()
                        .await;
                }
                if !models::is_gemini(&prefs.embedding_model) {
                    settings
                        .embedding(&prefs.embedding_model)?
                        .embed_points(&["Sapere".into()])
                        .await?;
                    return Ok(());
                }
                return settings
                    .text("qwen3.8-flash", Some(ThinkingLevel::Minimal))?
                    .verify()
                    .await;
            }
            _ => return Err("未知的模型服务商。".into()),
        };
        result
            .map_err(|_| "连接测试超时。".to_owned())?
            .map_err(|error| format!("连接测试失败：{error}"))
    }

    pub(crate) async fn save_model_preferences(
        &self,
        models: ModelPreferences,
        confirmed: bool,
        progress: impl Fn(EmbeddingProgress),
    ) -> Result<SettingsView, String> {
        models.validate()?;
        let _settings = self
            .settings_write
            .try_lock()
            .map_err(|_| "正在保存模型设置。")?;
        let saved = self.app_settings().await?;
        if saved.preferences().embedding_model != models.embedding_model {
            let _vectors = self
                .vector_access
                .try_write()
                .map_err(|_| "知识库正在使用向量，请稍后重试。")?;
            self.cancel_embedding
                .store(false, std::sync::atomic::Ordering::Release);
            self.rebuild_embeddings(&saved, &models, confirmed, progress)
                .await?;
        } else {
            self.db
                .query("UPSERT setting:app SET models = $models;")
                .bind(("models", models))
                .await
                .and_then(|r| r.check())
                .map_err(database_error)?;
        }
        self.get_settings().await
    }

    pub(crate) fn cancel_embedding_rebuild(&self) {
        self.cancel_embedding
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub(crate) async fn text_model(&self) -> Result<TextModel, String> {
        let settings = self.app_settings().await?;
        let prefs = settings.preferences();
        settings.text(
            &prefs.text_model,
            ThinkingLevel::parse(&prefs.text_thinking),
        )
    }

    pub(super) async fn chat_model(
        &self,
        model: Option<&str>,
        thinking: Option<&str>,
    ) -> Result<TextModel, String> {
        let settings = self.app_settings().await?;
        let prefs = settings.preferences();
        let model = model.filter(|s| !s.is_empty()).unwrap_or(&prefs.chat_model);
        if !models::is_text_model(model) {
            return Err("请选择支持的对话模型。".into());
        }
        let info = models::model_info(model);
        let requested = thinking
            .or_else(|| (model == prefs.chat_model).then_some(prefs.chat_thinking.as_str()));
        let thinking = requested
            .and_then(ThinkingLevel::parse)
            .filter(|level| info.thinking_levels.contains(level))
            .or(info.default_thinking);
        settings.text(model, thinking)
    }

    pub(super) async fn embedding_model(&self) -> Result<EmbeddingModel, String> {
        let settings = self.app_settings().await?;
        settings.embedding(&settings.preferences().embedding_model)
    }

    pub(crate) async fn list_chat_models(&self) -> Result<Vec<ChatModelInfo>, String> {
        let settings = self.app_settings().await?;
        let mut result = Vec::new();
        if let Ok(key) = settings.key("gemini-helium") {
            result.extend(
                GeminiClient::new(key)
                    .list_models()
                    .await
                    .unwrap_or_default(),
            );
            if !result.iter().any(|m| m.id == gemini::DEFAULT_MODEL) {
                result.push(models::model_info(gemini::DEFAULT_MODEL));
            }
        }
        if settings.key("qwen3.8-flash").is_ok() {
            result.extend(
                models::BAILIAN_TEXT_MODELS
                    .iter()
                    .map(|model| models::model_info(model)),
            );
        }
        let prefs = settings.preferences();
        if settings.key(&prefs.chat_model).is_ok()
            && !result.iter().any(|m| m.id == prefs.chat_model)
        {
            result.push(models::model_info(&prefs.chat_model));
        }
        if let Some(index) = result.iter().position(|m| m.id == prefs.chat_model) {
            let mut selected = result.remove(index);
            selected.default_thinking = ThinkingLevel::parse(&prefs.chat_thinking);
            result.insert(0, selected);
        }
        Ok(result)
    }

    pub(super) fn vector_guard(&self) -> Result<tokio::sync::RwLockReadGuard<'_, ()>, String> {
        self.vector_access
            .try_read()
            .map_err(|_| "正在重建知识库向量，请稍后重试。".into())
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct EmbeddingProgress {
    pub(crate) completed: usize,
    pub(crate) total: usize,
    pub(crate) committing: bool,
}

const COMPATIBLE_PATH: &str = "/compatible-mode/v1";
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

fn bailian_env_key() -> Option<String> {
    std::env::var("DASHSCOPE_API_KEY")
        .ok()
        .and_then(|key| normalize_key(&key))
}
fn normalize_key(input: &str) -> Option<String> {
    let trimmed = input.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}
fn mask_api_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_owned();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}••••••{suffix}")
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
        let old = AppSettings {
            bailian_region: Some("singapore".into()),
            bailian_workspace_id: Some("workspace-test".into()),
            ..Default::default()
        };
        assert_eq!(
            old.base_url(),
            "https://workspace-test.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1"
        );
        assert_eq!(
            old.endpoint(),
            "https://workspace-test.ap-southeast-1.maas.aliyuncs.com"
        );
    }

    #[test]
    fn masks_api_keys_safely() {
        assert_eq!(mask_api_key("short"), "••••••••");
        assert_eq!(mask_api_key("AIzaSy1234567890abcd"), "AIza••••••abcd");
    }

    #[test]
    fn saves_and_clears_gemini_api_key_in_database() {
        let runtime = crate::application_runtime().unwrap();
        runtime
            .block_on(runtime.spawn(async {
                let directory = tempfile::tempdir().unwrap();
                let library = Library::open(directory.path(), false).await.unwrap();

                let initial = library.get_settings().await.unwrap();
                assert!(!initial.has_saved_gemini_api_key);
                assert!(initial.masked_gemini_api_key.is_none());

                let saved = library
                    .save_provider("gemini", Some("  AIzaSyTestKey12345678  "), None)
                    .await
                    .unwrap();
                assert!(saved.has_saved_gemini_api_key);
                assert_eq!(
                    saved.masked_gemini_api_key.as_deref(),
                    Some("AIza••••••5678")
                );
                assert_eq!(
                    library
                        .app_settings()
                        .await
                        .unwrap()
                        .key("gemini-helium")
                        .unwrap(),
                    "AIzaSyTestKey12345678"
                );

                let cleared = library
                    .save_provider("gemini", Some("   "), None)
                    .await
                    .unwrap();
                assert!(!cleared.has_saved_gemini_api_key);
                assert!(cleared.masked_gemini_api_key.is_none());

                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
    #[test]
    fn preserves_legacy_credentials_when_saving_bailian_and_model_preferences() {
        crate::application_runtime().unwrap().block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let library = Library::open(directory.path(), false).await.unwrap();
            library
                .db
                .query("CREATE setting:app SET gemini_api_key = 'legacy-test-key';")
                .await
                .unwrap()
                .check()
                .unwrap();
            let old = library.get_settings().await.unwrap();
            assert!(old.has_saved_gemini_api_key);
            assert_eq!(old.models, ModelPreferences::default());

            library
                .save_provider(
                    "bailian",
                    Some("bailian-test-key"),
                    Some("https://workspace-test.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1/"),
                )
                .await
                .unwrap();
            let model = ModelPreferences {
                text_model: "qwen3.8-flash".into(),
                chat_model: "qwen4-max".into(),
                chat_thinking: "high".into(),
                embedding_model: "text-embedding-v4".into(),
                transcription_model: "qwen-audio-3.1-asr-flash-filetrans".into(),
                ..Default::default()
            };
            let settings = library
                .save_model_preferences(model.clone(), false, |_| {})
                .await
                .unwrap();
            assert_eq!(settings.models, model);
            assert!(settings.has_saved_gemini_api_key && settings.has_saved_bailian_api_key);
            assert_eq!(
                settings.bailian_base_url,
                "https://workspace-test.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1"
            );
            assert_eq!(
                library.app_settings().await.unwrap().endpoint(),
                "https://workspace-test.ap-southeast-1.maas.aliyuncs.com"
            );
            assert_eq!(library.text_model().await.unwrap().id, "qwen3.8-flash");
            assert_eq!(
                library.chat_model(None, None).await.unwrap().thinking,
                Some(ThinkingLevel::High)
            );
            assert_eq!(
                library
                    .chat_model(Some("gemini-helium"), None)
                    .await
                    .unwrap()
                    .id,
                "gemini-helium"
            );

            let updated = library
                .save_provider("gemini", Some("rotated-test-key"), None)
                .await
                .unwrap();
            assert!(updated.has_saved_bailian_api_key);
            assert_eq!(updated.models, model);
            library.shutdown().await.unwrap();
        });
    }
}

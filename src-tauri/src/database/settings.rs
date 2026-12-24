use serde::Serialize;
use surrealdb::types::RecordId;

use super::{Library, database_error};
use crate::ai::{
    AiConfig, ChatModelInfo, EmbeddingModel, ModelPreferences, Provider, TextModel,
    embedding_models, transcription_models,
};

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

impl Library {
    pub(super) async fn ai_config(&self) -> Result<AiConfig, String> {
        let record: Option<AiConfig> = self
            .db
            .select(RecordId::new("setting", "app"))
            .await
            .map_err(database_error)?;
        Ok(record.unwrap_or_default())
    }

    pub async fn get_settings(&self) -> Result<SettingsView, String> {
        let saved = self.ai_config().await?;
        let counts: Vec<usize> = self
            .db
            .query("SELECT VALUE count() FROM point GROUP ALL;")
            .await
            .and_then(|mut r| r.take(0))
            .map_err(database_error)?;
        let gemini_key = saved.saved_key(Provider::Gemini);
        let bailian_key = saved.saved_key(Provider::Bailian);
        Ok(SettingsView {
            has_saved_gemini_api_key: gemini_key.is_some(),
            masked_gemini_api_key: gemini_key.map(mask_api_key),
            has_env_gemini_api_key: AiConfig::env_key(Provider::Gemini).is_some(),
            has_saved_bailian_api_key: bailian_key.is_some(),
            masked_bailian_api_key: bailian_key.map(mask_api_key),
            has_env_bailian_api_key: AiConfig::env_key(Provider::Bailian).is_some(),
            bailian_base_url: saved.base_url(),
            text_models: saved.text_models(),
            embedding_models: embedding_models(),
            transcription_models: transcription_models(),
            models: saved.preferences(),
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
        let mut settings = self.ai_config().await?;
        settings.update_provider(provider, api_key, base_url)?;
        let _: Option<AiConfig> = self
            .db
            .upsert(RecordId::new("setting", "app"))
            .content(settings)
            .await
            .map_err(database_error)?;
        self.get_settings().await
    }

    pub(crate) async fn verify_provider(&self, provider: &str) -> Result<(), String> {
        self.ai_config().await?.verify_provider(provider).await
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
        let saved = self.ai_config().await?;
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
        self.ai_config().await?.text_model()
    }

    pub(super) async fn chat_model(
        &self,
        model: Option<&str>,
        thinking: Option<&str>,
    ) -> Result<TextModel, String> {
        self.ai_config().await?.chat_model(model, thinking)
    }

    pub(super) async fn embedding_model(&self) -> Result<EmbeddingModel, String> {
        let settings = self.ai_config().await?;
        settings.embedding(&settings.preferences().embedding_model)
    }

    pub(crate) async fn list_chat_models(&self) -> Result<Vec<ChatModelInfo>, String> {
        Ok(self.ai_config().await?.list_chat_models().await)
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
    use crate::ai::ThinkingLevel;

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
                        .ai_config()
                        .await
                        .unwrap()
                        .saved_key(Provider::Gemini)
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

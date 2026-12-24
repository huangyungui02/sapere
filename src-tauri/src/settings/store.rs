use std::sync::atomic::Ordering;

use serde::Serialize;
use surrealdb::types::RecordId;
use tauri::async_runtime::Mutex;

use crate::{
    ai::{
        AiConfig, ChatModelInfo, EmbeddingModel, ModelPreferences, Provider, TextModel,
        embedding_models, transcription_models,
    },
    db::{Database, database_error},
    topics,
};

#[derive(Default)]
pub(crate) struct SettingsState {
    write: Mutex<()>,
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

#[derive(Clone, Serialize)]
pub(crate) struct EmbeddingProgress {
    pub(crate) completed: usize,
    pub(crate) total: usize,
    pub(crate) committing: bool,
}

pub(crate) async fn ai_config(db: &Database) -> Result<AiConfig, String> {
    let record: Option<AiConfig> = db
        .db
        .select(RecordId::new("setting", "app"))
        .await
        .map_err(database_error)?;
    Ok(record.unwrap_or_default())
}

pub(crate) async fn get_settings(db: &Database) -> Result<SettingsView, String> {
    let saved = ai_config(db).await?;
    let counts: Vec<usize> = db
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
    db: &Database,
    state: &SettingsState,
    provider: &str,
    api_key: Option<&str>,
    base_url: Option<&str>,
) -> Result<SettingsView, String> {
    let _settings = state
        .write
        .try_lock()
        .map_err(|_| "正在保存模型设置。")?;
    let mut settings = ai_config(db).await?;
    settings.update_provider(provider, api_key, base_url)?;
    let _: Option<AiConfig> = db
        .db
        .upsert(RecordId::new("setting", "app"))
        .content(settings)
        .await
        .map_err(database_error)?;
    get_settings(db).await
}

pub(crate) async fn verify_provider(db: &Database, provider: &str) -> Result<(), String> {
    ai_config(db).await?.verify_provider(provider).await
}

pub(crate) async fn save_model_preferences(
    db: &Database,
    state: &SettingsState,
    models: ModelPreferences,
    confirmed: bool,
    progress: impl Fn(EmbeddingProgress),
) -> Result<SettingsView, String> {
    models.validate()?;
    let _settings = state
        .write
        .try_lock()
        .map_err(|_| "正在保存模型设置。")?;
    let saved = ai_config(db).await?;
    if saved.preferences().embedding_model != models.embedding_model {
        let _vectors = db
            .vector_access
            .try_write()
            .map_err(|_| "知识库正在使用向量，请稍后重试。")?;
        db.cancel_embedding.store(false, Ordering::Release);
        topics::rebuild_embeddings(db, &saved, &models, confirmed, progress).await?;
    } else {
        db.db
            .query("UPSERT setting:app SET models = $models;")
            .bind(("models", models))
            .await
            .and_then(|r| r.check())
            .map_err(database_error)?;
    }
    get_settings(db).await
}

pub(crate) fn cancel_embedding_rebuild(db: &Database) {
    db.cancel_embedding.store(true, Ordering::Release);
}

pub(crate) async fn text_model(db: &Database) -> Result<TextModel, String> {
    ai_config(db).await?.text_model()
}

pub(crate) async fn chat_model(
    db: &Database,
    model: Option<&str>,
    thinking: Option<&str>,
) -> Result<TextModel, String> {
    ai_config(db).await?.chat_model(model, thinking)
}

pub(crate) async fn embedding_model(db: &Database) -> Result<EmbeddingModel, String> {
    let settings = ai_config(db).await?;
    settings.embedding(&settings.preferences().embedding_model)
}

pub(crate) async fn list_chat_models(db: &Database) -> Result<Vec<ChatModelInfo>, String> {
    Ok(ai_config(db).await?.list_chat_models().await)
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
                let db = Database::open(directory.path(), false).await.unwrap();
                let state = SettingsState::default();

                let initial = get_settings(&db).await.unwrap();
                assert!(!initial.has_saved_gemini_api_key);
                assert!(initial.masked_gemini_api_key.is_none());

                let saved = save_provider(&db, &state, "gemini", Some("  AIzaSyTestKey12345678  "), None)
                    .await
                    .unwrap();
                assert!(saved.has_saved_gemini_api_key);
                assert_eq!(
                    saved.masked_gemini_api_key.as_deref(),
                    Some("AIza••••••5678")
                );
                assert_eq!(
                    ai_config(&db)
                        .await
                        .unwrap()
                        .saved_key(Provider::Gemini)
                        .unwrap(),
                    "AIzaSyTestKey12345678"
                );

                let cleared = save_provider(&db, &state, "gemini", Some("   "), None)
                    .await
                    .unwrap();
                assert!(!cleared.has_saved_gemini_api_key);
                assert!(cleared.masked_gemini_api_key.is_none());

                db.shutdown().await.unwrap();
            }))
            .unwrap();
    }

    #[test]
    fn preserves_legacy_credentials_when_saving_bailian_and_model_preferences() {
        crate::application_runtime().unwrap().block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let db = Database::open(directory.path(), false).await.unwrap();
            let state = SettingsState::default();
            db.db
                .query("CREATE setting:app SET gemini_api_key = 'legacy-test-key';")
                .await
                .unwrap()
                .check()
                .unwrap();
            let old = get_settings(&db).await.unwrap();
            assert!(old.has_saved_gemini_api_key);
            assert_eq!(old.models, ModelPreferences::default());

            save_provider(
                &db,
                &state,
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
            let settings = save_model_preferences(&db, &state, model.clone(), false, |_| {})
                .await
                .unwrap();
            assert_eq!(settings.models, model);
            assert!(settings.has_saved_gemini_api_key && settings.has_saved_bailian_api_key);
            assert_eq!(
                settings.bailian_base_url,
                "https://workspace-test.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1"
            );
            assert_eq!(text_model(&db).await.unwrap().id, "qwen3.8-flash");
            assert_eq!(
                chat_model(&db, None, None).await.unwrap().thinking,
                Some(ThinkingLevel::High)
            );
            assert_eq!(
                chat_model(&db, Some("gemini-helium"), None)
                    .await
                    .unwrap()
                    .id,
                "gemini-helium"
            );

            let updated = save_provider(&db, &state, "gemini", Some("rotated-test-key"), None)
                .await
                .unwrap();
            assert!(updated.has_saved_bailian_api_key);
            assert_eq!(updated.models, model);
            db.shutdown().await.unwrap();
        });
    }
}

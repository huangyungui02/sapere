use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use crate::providers::gemini;

use super::{Library, database_error};

const SETTINGS_RECORD_ID: &str = "app";

#[derive(Clone, Default, Serialize, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct AppSettings {
    gemini_api_key: Option<String>,
}

#[derive(Clone, Serialize)]
pub(crate) struct SettingsView {
    pub(crate) has_saved_gemini_api_key: bool,
    pub(crate) masked_gemini_api_key: Option<String>,
    pub(crate) has_env_gemini_api_key: bool,
}

impl Library {
    pub async fn get_settings(&self) -> Result<SettingsView, String> {
        let saved = self.saved_gemini_api_key().await?;
        Ok(build_settings_view(saved.as_deref()))
    }

    pub async fn save_gemini_api_key(&self, api_key: &str) -> Result<SettingsView, String> {
        let normalized = normalize_key(api_key);
        let record = RecordId::new("setting", SETTINGS_RECORD_ID.to_owned());
        let settings = AppSettings {
            gemini_api_key: normalized.clone(),
        };
        let _: Option<AppSettings> = self
            .db
            .upsert(record)
            .content(settings)
            .await
            .map_err(database_error)?;
        Ok(build_settings_view(normalized.as_deref()))
    }

    pub async fn resolve_gemini_api_key(&self) -> Result<String, String> {
        if let Some(saved) = self.saved_gemini_api_key().await? {
            return Ok(saved);
        }
        gemini::env_api_key().ok_or_else(|| {
            "请先在「设置」中配置 Gemini API Key（或设置环境变量 GEMINI_API_KEY）。".to_owned()
        })
    }

    async fn saved_gemini_api_key(&self) -> Result<Option<String>, String> {
        let record: Option<AppSettings> = self
            .db
            .select(RecordId::new("setting", SETTINGS_RECORD_ID.to_owned()))
            .await
            .map_err(database_error)?;
        Ok(record
            .and_then(|item| item.gemini_api_key)
            .and_then(|value| normalize_key(&value)))
    }
}

fn normalize_key(input: &str) -> Option<String> {
    let trimmed = input.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn build_settings_view(saved: Option<&str>) -> SettingsView {
    SettingsView {
        has_saved_gemini_api_key: saved.is_some(),
        masked_gemini_api_key: saved.map(mask_api_key),
        has_env_gemini_api_key: gemini::env_api_key().is_some(),
    }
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
                    .save_gemini_api_key("  AIzaSyTestKey12345678  ")
                    .await
                    .unwrap();
                assert!(saved.has_saved_gemini_api_key);
                assert_eq!(saved.masked_gemini_api_key.as_deref(), Some("AIza••••••5678"));
                assert_eq!(
                    library.resolve_gemini_api_key().await.unwrap(),
                    "AIzaSyTestKey12345678"
                );

                let cleared = library.save_gemini_api_key("   ").await.unwrap();
                assert!(!cleared.has_saved_gemini_api_key);
                assert!(cleared.masked_gemini_api_key.is_none());

                library.shutdown().await.unwrap();
            }))
            .unwrap();
    }
}

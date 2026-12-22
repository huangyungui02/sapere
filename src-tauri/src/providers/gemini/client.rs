use std::time::Duration;

use futures::StreamExt;
use reqwest::StatusCode;
use rig_core::{
    Model,
    catalog::{ModelFacts, ModelSpec, ReasoningSupport},
    completion::{CompletionRequest, Effort, FinishReason},
    error::ProviderError,
    message::Message,
    providers::{
        gemini::{Gemini, PROVIDER_NAME, completion::GenerateContent},
        registry::ProviderId,
    },
    streaming::{Item, StreamEvent},
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;

use super::models::{ThinkingLevel, thinking_levels_for_model};

pub(crate) const DEFAULT_MODEL: &str = "gemini-helium";
pub(crate) const DEFAULT_THINKING_LEVEL: ThinkingLevel = ThinkingLevel::Minimal;
const EMBEDDING_MODEL: &str = "gemini-embedding-2";
pub(crate) const EMBEDDING_DIMENSIONS: usize = 768;

#[derive(Clone)]
pub(crate) struct GeminiClient {
    pub(super) rig: Gemini,
}

pub(crate) fn env_api_key() -> Option<String> {
    std::env::var("GEMINI_API_KEY")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

impl GeminiClient {
    pub(crate) fn new(api_key: String) -> Self {
        Self {
            rig: Gemini::new(api_key),
        }
    }

    pub(crate) fn completion(&self, model: &str) -> Model<GenerateContent> {
        let mut completion = self.rig.completion(model);
        // Rig 0.47.2 does not list Helium yet, including its XHigh thinking level.
        if model.eq_ignore_ascii_case(DEFAULT_MODEL) {
            let (levels, default) = thinking_levels_for_model(model);
            let provider = ProviderId::catalog(PROVIDER_NAME).expect("Gemini provider");
            let mut spec = ModelSpec::new(provider, model)
                .with_reasoning(ReasoningSupport::Listed {
                    levels: levels.into_iter().map(Into::into).collect(),
                    budget: None,
                    can_disable: false,
                    default: default.map(Into::into),
                })
                .with_tools(true);
            spec.structured_output = true;
            completion.wire = completion.wire.with_facts(ModelFacts::new(spec));
        }
        completion
    }

    pub(crate) async fn embed_points(&self, points: &[String]) -> Result<Vec<Vec<f64>>, String> {
        if points.is_empty() {
            return Ok(Vec::new());
        }
        let inputs = points
            .iter()
            .map(|point| format!("task: sentence similarity | query: {point}"))
            .collect::<Vec<_>>();
        let model = self
            .rig
            .embedding(EMBEDDING_MODEL, Some(EMBEDDING_DIMENSIONS));
        let result = tokio::time::timeout(Duration::from_secs(15), model.call(inputs))
            .await
            .map_err(|_| "Gemini 向量请求超时。".to_owned())?
            .map_err(|error| rig_error(error, "向量请求"))?;
        let vectors: Vec<_> = result
            .embeddings
            .into_iter()
            .map(|embedding| embedding.vec)
            .collect();
        if vectors.len() != points.len()
            || vectors.iter().any(|vector| {
                vector.len() != EMBEDDING_DIMENSIONS
                    || vector.iter().any(|value| !value.is_finite())
                    || vector.iter().all(|value| *value == 0.0)
            })
        {
            return Err("Gemini 返回的向量与知识卡片不匹配。".into());
        }
        Ok(vectors)
    }

    pub(crate) async fn generate_json<T: DeserializeOwned + JsonSchema>(
        &self,
        model: &str,
        system_instruction: &str,
        user_text: &str,
        thinking: ThinkingLevel,
        timeout: Duration,
    ) -> Result<T, String> {
        let mut schema = schemars::schema_for!(T);
        schema.remove("$schema");
        let request = CompletionRequest::new(user_text)
            .preamble(system_instruction)
            .output_schema(schema)
            .reasoning(Effort::from(thinking));
        let response = tokio::time::timeout(timeout, self.completion(model).call(request))
            .await
            .map_err(|_| "Gemini 请求超时。".to_owned())?
            .map_err(|error| rig_error(error, "请求"))?;
        if response.finish_reason() != Some(FinishReason::Stop) {
            return Err("Gemini 未能完整返回结果。".into());
        }
        serde_json::from_str(&response.text())
            .map_err(|_| "Gemini 返回了无效的提炼结果。".to_owned())
    }

    pub(crate) async fn stream_chat<F>(
        &self,
        model: &str,
        system_instruction: &str,
        turns: Vec<Message>,
        thinking: Option<ThinkingLevel>,
        timeout: Duration,
        mut on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str) + Send,
    {
        let mut request = CompletionRequest::from(turns).preamble(system_instruction);
        if let Some(level) = thinking {
            request = request.reasoning(Effort::from(level));
        }
        let mut stream = self
            .completion(model)
            .with_idle_timeout(Some(timeout))
            .stream(request)
            .map_err(|error| rig_error(error, "对话"))?;
        let response = tokio::time::timeout(Duration::from_secs(600), async {
            while let Some(item) = stream.next().await {
                if let Item::Event(StreamEvent::Text { text, .. }) = item? {
                    on_delta(&text);
                }
            }
            stream.finish().await
        })
        .await
        .map_err(|_| "Gemini 对话响应超时。".to_owned())?
        .map_err(|error| rig_error(error, "对话"))?;
        let text = response.text().trim().to_owned();
        if text.is_empty() {
            return Err("Gemini 未返回对话内容。".into());
        }
        Ok(text)
    }
}

pub(super) fn rig_error(error: ProviderError, action: &str) -> String {
    if let Some(status) = error.provider_response_status() {
        return http_error(status, action);
    }
    match error {
        ProviderError::Stalled(_) => format!("Gemini {action}超时。"),
        ProviderError::Http(_) => "无法连接到 Gemini。请检查网络后重试。".into(),
        error => format!("Gemini {action}失败：{error}"),
    }
}

pub(super) fn http_error(status: StatusCode, action: &str) -> String {
    match status.as_u16() {
        401 | 403 => "Gemini 拒绝了 API 凭据。请检查设置中的 Gemini API Key 及其权限。".into(),
        429 => "Gemini 请求达到速率或配额限制（HTTP 429）。请稍后重试。".into(),
        code => format!("Gemini {action}失败（HTTP {code}）。"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::{
        operation::Completion,
        wire::{Body, Mode, Operation, Wire},
    };

    #[test]
    fn encodes_helium_structured_output_at_every_supported_thinking_level() {
        let client = GeminiClient::new("test-key".into());
        let model = client.completion(DEFAULT_MODEL);
        let (levels, _) = thinking_levels_for_model(DEFAULT_MODEL);

        for level in levels {
            let effort = Effort::from(level);
            let request = CompletionRequest::new("知识卡片")
                .preamble("提炼观点")
                .output_schema(schemars::schema_for!(Vec<String>))
                .reasoning(effort);
            let request = Completion::prepare(request, &model.wire.describe()).unwrap();
            let encoded = model.wire.encode(request, Mode::Unary).unwrap();
            let Body::Bytes(bytes) = encoded.request.body() else {
                panic!("expected JSON request");
            };
            let body: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            assert_eq!(
                body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
                effort.as_str()
            );
            assert_eq!(
                body["generationConfig"]["responseMimeType"],
                "application/json"
            );
            assert_eq!(
                body["generationConfig"]["responseJsonSchema"]["type"],
                "array"
            );
            assert_eq!(body["systemInstruction"]["parts"][0]["text"], "提炼观点");
        }
    }
}

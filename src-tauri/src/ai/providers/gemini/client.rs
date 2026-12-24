use reqwest::StatusCode;
use rig_core::{
    DynModel, Model,
    catalog::{ModelFacts, ModelSpec, ReasoningSupport},
    error::ProviderError,
    operation::Embedding,
    providers::{
        gemini::{Gemini, PROVIDER_NAME, completion::GenerateContent},
        registry::ProviderId,
    },
};

use super::{
    super::super::{EMBEDDING_DIMENSIONS, ThinkingLevel},
    models::thinking_levels_for_model,
};

pub(crate) const DEFAULT_MODEL: &str = "gemini-helium";
pub(crate) const DEFAULT_THINKING_LEVEL: ThinkingLevel = ThinkingLevel::Minimal;

#[derive(Clone)]
pub(crate) struct GeminiClient {
    pub(super) rig: Gemini,
}

pub(in crate::ai) fn embedding(key: &str, id: &str) -> DynModel<Embedding> {
    Gemini::new(key.to_owned())
        .embedding(id, Some(EMBEDDING_DIMENSIONS))
        .erase()
}

pub(in crate::ai) fn embedding_input(text: &str) -> String {
    format!("task: sentence similarity | query: {text}")
}

impl GeminiClient {
    pub(crate) fn new(api_key: String) -> Self {
        Self {
            rig: Gemini::new(api_key),
        }
    }

    pub(in crate::ai) async fn verify(&self) -> Result<(), ProviderError> {
        self.rig.verify().await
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
    use rig_core::completion::{CompletionRequest, Effort};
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

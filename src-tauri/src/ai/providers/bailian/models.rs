use rig_core::{
    Model,
    catalog::{Compat, ModelFacts, ModelSpec},
    completion::Effort,
    operation::Embedding,
    providers::{
        openai::{OpenAI, OpenAIConfig, wire::Chat},
        registry::ProviderId,
    },
};
use serde_json::{Value, json};

use super::super::super::{ChatModelInfo, EMBEDDING_DIMENSIONS, ThinkingLevel};

pub(in crate::ai) const DEFAULT_MODEL: &str = "qwen3.8-flash";
pub(in crate::ai) const TEXT_MODELS: &[&str] =
    &[DEFAULT_MODEL, "qwen3.8-max", "qwen4-max", "qwen3.7-plus"];
pub(in crate::ai) const EMBEDDING_MODELS: &[&str] =
    &["qwen3.7-text-embedding", "text-embedding-v4"];
pub(in crate::ai) const TRANSCRIPTION_MODEL: &str = "qwen-audio-3.1-asr-flash-filetrans";

pub(in crate::ai) fn model_info(model: &str) -> ChatModelInfo {
    let thinking_levels = if model == "qwen4-max" {
        vec![
            ThinkingLevel::Minimal,
            ThinkingLevel::Low,
            ThinkingLevel::High,
            ThinkingLevel::Xhigh,
        ]
    } else {
        vec![
            ThinkingLevel::Minimal,
            ThinkingLevel::Low,
            ThinkingLevel::Medium,
            ThinkingLevel::High,
        ]
    };
    ChatModelInfo {
        id: model.to_owned(),
        display_name: model.to_owned(),
        thinking_levels,
        default_thinking: Some(ThinkingLevel::Minimal),
    }
}

fn client(key: &str, base_url: &str) -> OpenAI {
    OpenAIConfig::new(key.to_owned())
        .with_base_url(base_url)
        .client()
}

pub(in crate::ai) fn embedding(
    key: &str,
    base_url: &str,
    id: &str,
) -> rig_core::DynModel<Embedding> {
    client(key, base_url)
        .embedding(id, Some(EMBEDDING_DIMENSIONS))
        .erase()
}

pub(in crate::ai) fn completion(key: &str, base_url: &str, id: &str) -> Model<Chat> {
    let mut model = client(key, base_url).chat(id);
    // The OpenAI catalog does not include these Bailian model IDs.
    let mut spec = ModelSpec::new(ProviderId::catalog("openai").expect("OpenAI provider"), id)
        .with_tools(true)
        .with_compat(Compat::default().with_reasoning_field("reasoning_content"));
    spec.structured_output = true;
    model.wire = model.wire.with_facts(ModelFacts::new(spec));
    model
}

pub(in crate::ai) fn thinking_params(id: &str, thinking: Option<ThinkingLevel>) -> Value {
    let level = thinking.unwrap_or(ThinkingLevel::Minimal);
    if level == ThinkingLevel::Minimal {
        json!({"enable_thinking": false})
    } else if id == "qwen3.7-plus" {
        let budget = match level {
            ThinkingLevel::Low => 4096,
            ThinkingLevel::Medium => 16384,
            _ => 32768,
        };
        json!({"enable_thinking": true, "thinking_budget": budget})
    } else {
        let effort = if level == ThinkingLevel::High && id != "qwen4-max" {
            "xhigh"
        } else {
            Effort::from(level).as_str()
        };
        json!({"enable_thinking": true, "reasoning_effort": effort})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::{
        completion::CompletionRequest,
        operation::Completion,
        wire::{Body, Mode, Operation, Wire},
    };

    #[test]
    fn bailian_uses_chat_completions_and_native_json_schema() {
        let id = DEFAULT_MODEL;
        let model = completion(
            "test-key",
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
            id,
        );
        let selected = crate::ai::TextModel::new(
            id,
            Some(ThinkingLevel::Minimal),
            crate::ai::providers::Credentials::Bailian {
                key: "test-key".into(),
                base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1".into(),
            },
        );
        let request = selected.request(
            CompletionRequest::new("提取知识卡片")
                .output_schema(schemars::schema_for!(Vec<String>)),
        );
        let request = Completion::prepare(request, &model.wire.describe()).unwrap();
        let encoded = model.wire.encode(request, Mode::Unary).unwrap();
        let Body::Bytes(bytes) = encoded.request.body() else {
            panic!("expected JSON request");
        };
        let body: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(body["model"], "qwen3.8-flash");
        assert_eq!(body["enable_thinking"], false);
        assert_eq!(body["response_format"]["type"], "json_schema");
        assert_eq!(
            body["response_format"]["json_schema"]["schema"]["type"],
            "array"
        );
    }

    #[test]
    fn bailian_embedding_requests_the_existing_vector_width() {
        let model = client(
            "test-key",
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
        )
        .embedding("text-embedding-v4", Some(EMBEDDING_DIMENSIONS));
        let encoded = model
            .wire
            .encode(vec!["测试".into()].into(), Mode::Unary)
            .unwrap();
        let Body::Bytes(bytes) = encoded.request.body() else {
            panic!("expected JSON request");
        };
        let body: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(body["dimensions"], EMBEDDING_DIMENSIONS);
        assert_eq!(body["model"], "text-embedding-v4");
    }
}

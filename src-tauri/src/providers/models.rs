use std::time::Duration;

use futures::StreamExt;
use rig_core::{
    DynModel,
    catalog::{Compat, ModelFacts, ModelSpec},
    completion::{CompletionRequest, Effort, FinishReason, GenerationOptions},
    message::Message,
    operation::Completion,
    providers::{
        gemini::Gemini,
        openai::{OpenAI, OpenAIConfig},
        registry::ProviderId,
    },
    streaming::{Item, StreamEvent},
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::gemini::{
    ChatModelInfo, EMBEDDING_DIMENSIONS, GeminiClient, ThinkingLevel, is_supported_chat_model,
    thinking_levels_for_model,
};

pub(crate) const BAILIAN_TEXT_MODELS: &[&str] =
    &["qwen3.8-flash", "qwen3.8-max", "qwen4-max", "qwen3.7-plus"];
pub(crate) const EMBEDDING_MODELS: &[&str] = &[
    "gemini-embedding-2",
    "qwen3.7-text-embedding",
    "text-embedding-v4",
];
pub(crate) const TRANSCRIPTION_MODELS: &[&str] =
    &["gemini-transcribe-1", "qwen-audio-3.1-asr-flash-filetrans"];

pub(crate) fn is_gemini(model: &str) -> bool {
    model.starts_with("gemini-")
}
pub(crate) fn is_text_model(model: &str) -> bool {
    (is_gemini(model) && is_supported_chat_model(model)) || BAILIAN_TEXT_MODELS.contains(&model)
}

pub(crate) fn model_info(model: &str) -> ChatModelInfo {
    let (thinking_levels, default_thinking) = if is_gemini(model) {
        thinking_levels_for_model(model)
    } else {
        let levels = if model == "qwen4-max" {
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
        (levels, Some(ThinkingLevel::Minimal))
    };
    ChatModelInfo {
        id: model.to_owned(),
        display_name: model.to_owned(),
        thinking_levels,
        default_thinking,
    }
}

pub(crate) fn bailian_client(key: String, base_url: &str) -> OpenAI {
    OpenAIConfig::new(key).with_base_url(base_url).client()
}

fn bailian_completion(
    key: &str,
    base_url: &str,
    id: &str,
) -> rig_core::Model<rig_core::providers::openai::wire::Chat> {
    let mut model = bailian_client(key.to_owned(), base_url).chat(id);
    // The OpenAI catalog does not include these Bailian model IDs.
    let mut spec = ModelSpec::new(ProviderId::catalog("openai").expect("OpenAI provider"), id)
        .with_tools(true)
        .with_compat(Compat::default().with_reasoning_field("reasoning_content"));
    spec.structured_output = true;
    model.wire = model.wire.with_facts(ModelFacts::new(spec));
    model
}

#[derive(Clone)]
pub(crate) struct TextModel {
    pub(crate) id: String,
    pub(crate) thinking: Option<ThinkingLevel>,
    key: String,
    base_url: String,
}

impl TextModel {
    pub(crate) fn new(
        id: String,
        thinking: Option<ThinkingLevel>,
        key: String,
        base_url: String,
    ) -> Self {
        Self {
            id,
            thinking,
            key,
            base_url,
        }
    }

    pub(crate) fn completion(&self, timeout: Duration) -> DynModel<Completion> {
        if is_gemini(&self.id) {
            GeminiClient::new(self.key.clone())
                .completion(&self.id)
                .with_idle_timeout(Some(timeout))
                .erase()
        } else {
            let model = bailian_completion(&self.key, &self.base_url, &self.id);
            model.with_idle_timeout(Some(timeout)).erase()
        }
    }

    pub(crate) fn generation_options(&self) -> GenerationOptions {
        let mut options = GenerationOptions::default();
        if is_gemini(&self.id)
            && let Some(level) = self.thinking
        {
            options = options.reasoning(Effort::from(level));
        }
        options
    }

    pub(crate) fn additional_params(&self) -> Option<Value> {
        if is_gemini(&self.id) {
            return None;
        }
        let level = self.thinking.unwrap_or(ThinkingLevel::Minimal);
        if level == ThinkingLevel::Minimal {
            Some(json!({"enable_thinking": false}))
        } else if self.id == "qwen3.7-plus" {
            let budget = match level {
                ThinkingLevel::Low => 4096,
                ThinkingLevel::Medium => 16384,
                _ => 32768,
            };
            Some(json!({"enable_thinking": true, "thinking_budget": budget}))
        } else {
            let effort = if level == ThinkingLevel::High && self.id != "qwen4-max" {
                "xhigh"
            } else {
                Effort::from(level).as_str()
            };
            Some(json!({"enable_thinking": true, "reasoning_effort": effort}))
        }
    }

    fn request(&self, request: CompletionRequest) -> CompletionRequest {
        let mut request = request;
        if is_gemini(&self.id)
            && let Some(level) = self.thinking
        {
            request = request.reasoning(Effort::from(level));
        }
        if let Some(params) = self.additional_params() {
            request = request.additional_params(params);
        }
        request
    }

    pub(crate) async fn verify(&self) -> Result<(), String> {
        let timeout = Duration::from_secs(15);
        let request = self.request(CompletionRequest::new("Reply OK.").max_tokens(16));
        tokio::time::timeout(timeout, self.completion(timeout).call(request))
            .await
            .map_err(|_| "连接测试超时。".to_owned())?
            .map_err(|error| format!("连接测试失败：{error}"))?;
        Ok(())
    }

    pub(crate) async fn generate_json<T: DeserializeOwned + JsonSchema>(
        &self,
        instructions: &str,
        input: &str,
        timeout: Duration,
    ) -> Result<T, String> {
        let mut schema = schemars::schema_for!(T);
        schema.remove("$schema");
        let request = self.request(
            CompletionRequest::new(input)
                .preamble(instructions)
                .output_schema(schema),
        );
        let model = self.completion(timeout);
        let response = tokio::time::timeout(timeout, async {
            if !is_gemini(&self.id) && self.thinking != Some(ThinkingLevel::Minimal) {
                model.stream(request)?.finish().await
            } else {
                model.call(request).await
            }
        })
        .await
        .map_err(|_| format!("{} 请求超时。", self.id))?
        .map_err(|error| format!("{} 请求失败：{error}", self.id))?;
        if response.finish_reason() != Some(FinishReason::Stop) {
            return Err(format!("{} 未能完整返回结果。", self.id));
        }
        serde_json::from_str(&response.text())
            .map_err(|_| format!("{} 返回了无效的提炼结果。", self.id))
    }

    pub(crate) async fn stream_chat<F>(
        &self,
        instructions: &str,
        turns: Vec<Message>,
        timeout: Duration,
        mut on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str) + Send,
    {
        let request = self.request(CompletionRequest::from(turns).preamble(instructions));
        let mut stream = self
            .completion(timeout)
            .stream(request)
            .map_err(|error| error.to_string())?;
        let response = tokio::time::timeout(Duration::from_secs(600), async {
            while let Some(item) = stream.next().await {
                if let Item::Event(StreamEvent::Text { text, .. }) = item? {
                    on_delta(&text);
                }
            }
            stream.finish().await
        })
        .await
        .map_err(|_| format!("{} 对话响应超时。", self.id))?
        .map_err(|error| format!("{} 对话失败：{error}", self.id))?;
        let text = response.text().trim().to_owned();
        if text.is_empty() {
            return Err(format!("{} 未返回对话内容。", self.id));
        }
        Ok(text)
    }
}

#[derive(Clone)]
pub(crate) struct EmbeddingModel {
    pub(crate) id: String,
    key: String,
    base_url: String,
}

impl EmbeddingModel {
    pub(crate) fn new(id: String, key: String, base_url: String) -> Self {
        Self { id, key, base_url }
    }

    pub(crate) async fn embed_points(&self, points: &[String]) -> Result<Vec<Vec<f64>>, String> {
        let mut vectors = Vec::with_capacity(points.len());
        for batch in points.chunks(10) {
            let response = if is_gemini(&self.id) {
                let inputs = batch
                    .iter()
                    .map(|point| format!("task: sentence similarity | query: {point}"))
                    .collect::<Vec<_>>();
                let model =
                    Gemini::new(self.key.clone()).embedding(&self.id, Some(EMBEDDING_DIMENSIONS));
                tokio::time::timeout(Duration::from_secs(30), model.call(inputs)).await
            } else {
                let model = bailian_client(self.key.clone(), &self.base_url)
                    .embedding(&self.id, Some(EMBEDDING_DIMENSIONS));
                tokio::time::timeout(Duration::from_secs(30), model.call(batch.to_vec())).await
            }
            .map_err(|_| format!("{} 向量请求超时。", self.id))?
            .map_err(|error| format!("{} 向量请求失败：{error}", self.id))?;
            let mut batch_vectors: Vec<_> = response
                .embeddings
                .into_iter()
                .map(|embedding| embedding.vec)
                .collect();
            if batch_vectors.len() != batch.len()
                || batch_vectors.iter().any(|vector| {
                    vector.len() != EMBEDDING_DIMENSIONS
                        || vector.iter().any(|v| !v.is_finite())
                        || vector.iter().all(|v| *v == 0.0)
                })
            {
                return Err(format!("{} 返回了无效向量。", self.id));
            }
            vectors.append(&mut batch_vectors);
        }
        Ok(vectors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::wire::{Body, Mode, Operation, Wire};

    #[test]
    fn bailian_uses_chat_completions_and_native_json_schema() {
        let selected = TextModel::new(
            "qwen3.8-flash".into(),
            Some(ThinkingLevel::Minimal),
            "test-key".into(),
            "https://dashscope.aliyuncs.com/compatible-mode/v1".into(),
        );
        let model = bailian_completion(&selected.key, &selected.base_url, &selected.id);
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
        let model = bailian_client(
            "test-key".into(),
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

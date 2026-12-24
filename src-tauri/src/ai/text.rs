use std::{sync::Arc, time::Duration};

use futures::StreamExt;
use rig_agent::AgentBuilder;
use rig_core::{
    DynModel,
    completion::{CompletionRequest, Effort, FinishReason, GenerationOptions},
    message::Message,
    operation::Completion,
    streaming::{Item, StreamEvent},
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{
    ThinkingLevel,
    providers::{Credentials, bailian, gemini},
};

#[derive(Clone)]
pub(crate) struct TextModel {
    pub(crate) id: String,
    #[cfg(test)]
    pub(crate) thinking: Option<ThinkingLevel>,
    model: Arc<dyn Fn(Duration) -> DynModel<Completion> + Send + Sync>,
    reasoning: Option<Effort>,
    params: Option<Value>,
    stream_structured: bool,
}

impl TextModel {
    pub(super) fn new(id: &str, thinking: Option<ThinkingLevel>, credentials: Credentials) -> Self {
        let model: Arc<dyn Fn(Duration) -> DynModel<Completion> + Send + Sync>;
        let (reasoning, params, stream_structured) = match credentials {
            Credentials::Gemini(key) => {
                let completion = gemini::GeminiClient::new(key).completion(id);
                model = Arc::new(move |timeout| {
                    completion.clone().with_idle_timeout(Some(timeout)).erase()
                });
                (thinking.map(Effort::from), None, false)
            }
            Credentials::Bailian { key, base_url } => {
                let completion = bailian::completion(&key, &base_url, id);
                model = Arc::new(move |timeout| {
                    completion.clone().with_idle_timeout(Some(timeout)).erase()
                });
                (
                    None,
                    Some(bailian::thinking_params(id, thinking)),
                    thinking != Some(ThinkingLevel::Minimal),
                )
            }
        };
        Self {
            id: id.to_owned(),
            #[cfg(test)]
            thinking,
            model,
            reasoning,
            params,
            stream_structured,
        }
    }

    pub(crate) fn agent_builder(&self, timeout: Duration) -> AgentBuilder {
        let mut options = GenerationOptions::default();
        if let Some(effort) = self.reasoning {
            options = options.reasoning(effort);
        }
        let builder = AgentBuilder::new((self.model)(timeout)).options(options);
        match &self.params {
            Some(params) => builder.additional_params(params.clone()),
            None => builder,
        }
    }

    pub(super) fn request(&self, mut request: CompletionRequest) -> CompletionRequest {
        if let Some(effort) = self.reasoning {
            request = request.reasoning(effort);
        }
        if let Some(params) = &self.params {
            request = request.additional_params(params.clone());
        }
        request
    }

    pub(crate) async fn verify(&self) -> Result<(), String> {
        let timeout = Duration::from_secs(15);
        let request = self.request(CompletionRequest::new("Reply OK.").max_tokens(16));
        tokio::time::timeout(timeout, (self.model)(timeout).call(request))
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
        let model = (self.model)(timeout);
        let response = tokio::time::timeout(timeout, async {
            if self.stream_structured {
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
        let mut stream = (self.model)(timeout)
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

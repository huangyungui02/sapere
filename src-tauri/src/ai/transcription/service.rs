use std::fs::File;

use reqwest::Url;

use crate::transcript::TranscriptSegment;

use super::super::{
    AiConfig,
    models::transcription_provider,
    providers::{Credentials, bailian, gemini},
};

pub(crate) enum TranscriptionProgress {
    Uploading,
    Transcribing,
}

pub(in crate::ai) type ReportProgress<'a> = &'a (dyn Fn(TranscriptionProgress) + Send + Sync);

pub(crate) enum AudioInputKind {
    File,
    Url,
}

pub(crate) struct AudioFile {
    pub file: File,
    pub mime_type: &'static str,
    pub filename: String,
}

pub(crate) enum AudioInput {
    File(AudioFile),
    Url(Url),
}

pub(crate) struct TranscriptionModel {
    id: String,
    credentials: Credentials,
}

impl AiConfig {
    pub(crate) fn transcription_model(&self) -> Result<TranscriptionModel, String> {
        let id = self.preferences().transcription_model;
        let provider = transcription_provider(&id).ok_or("请选择支持的音频转录模型。")?;
        Ok(TranscriptionModel {
            id,
            credentials: self.credentials(provider)?,
        })
    }
}

impl TranscriptionModel {
    pub(crate) fn input_kind(&self) -> AudioInputKind {
        match self.credentials {
            Credentials::Gemini(_) => AudioInputKind::File,
            Credentials::Bailian { .. } => AudioInputKind::Url,
        }
    }

    pub(crate) async fn transcribe(
        &self,
        input: AudioInput,
        vocabulary: &[String],
        report: ReportProgress<'_>,
    ) -> Result<Vec<TranscriptSegment>, String> {
        let timed_text = match (&self.credentials, input) {
            (Credentials::Gemini(key), AudioInput::File(audio)) => {
                gemini::transcribe(key.clone(), &self.id, audio, vocabulary, report).await?
            }
            (Credentials::Bailian { key, base_url }, AudioInput::Url(url)) => {
                bailian::transcribe(key, base_url, &self.id, url.as_str(), vocabulary, report)
                    .await?
            }
            _ => return Err("音频输入与所选转录模型要求的类型不符。".into()),
        };
        super::segment_transcript(timed_text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_inputs_that_do_not_match_the_selected_model() {
        let gemini = TranscriptionModel {
            id: gemini::TRANSCRIPTION_MODEL.into(),
            credentials: Credentials::Gemini("test-key".into()),
        };
        let bailian = TranscriptionModel {
            id: bailian::TRANSCRIPTION_MODEL.into(),
            credentials: Credentials::Bailian {
                key: "test-key".into(),
                base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1".into(),
            },
        };
        assert!(matches!(gemini.input_kind(), AudioInputKind::File));
        assert!(matches!(bailian.input_kind(), AudioInputKind::Url));

        let url = AudioInput::Url(Url::parse("https://example.com/audio.mp3").unwrap());
        let file = AudioInput::File(AudioFile {
            file: tempfile::tempfile().unwrap(),
            mime_type: "audio/mp3",
            filename: "audio.mp3".into(),
        });
        for (model, input) in [(gemini, url), (bailian, file)] {
            let result = futures::executor::block_on(model.transcribe(input, &[], &|_| {
                panic!("incompatible input must fail before contacting a provider");
            }));
            assert_eq!(
                result.unwrap_err(),
                "音频输入与所选转录模型要求的类型不符。"
            );
        }
    }
}

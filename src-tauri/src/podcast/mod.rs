pub(crate) mod analysis;
pub(crate) mod transcribe;
pub(crate) mod xiaoyuzhou;

use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

#[derive(Clone, Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub(crate) enum ExtractProgress {
    Downloading { bytes: u64, total: Option<u64> },
    Splitting { chunks: usize },
    Transcribing { completed: usize, total: usize },
    Analyzing,
}

#[derive(Clone)]
pub(crate) struct EpisodeContext {
    pub title: String,
    pub author: Option<String>,
    pub show_title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct TranscriptSegment {
    pub start_secs: u32,
    pub text: String,
}

pub(crate) fn format_timestamp(secs: u32) -> String {
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

pub(crate) fn format_transcript(segments: &[TranscriptSegment]) -> String {
    segments
        .iter()
        .map(|segment| format!("{} {}", format_timestamp(segment.start_secs), segment.text))
        .collect::<Vec<_>>()
        .join("\n\n")
}

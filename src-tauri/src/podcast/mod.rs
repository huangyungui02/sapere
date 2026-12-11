pub(crate) mod analysis;
pub(crate) mod transcribe;
pub(crate) mod xiaoyuzhou;

use serde::Serialize;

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

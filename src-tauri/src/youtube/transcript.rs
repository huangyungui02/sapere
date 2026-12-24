use std::time::Duration;

use serde::Deserialize;
use tauri::{
    AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder, webview::NewWindowResponse,
};
use tokio::{
    sync::mpsc,
    time::{sleep, timeout},
};

use crate::transcript::TranscriptSegment;

use super::video::{HOST, is_video_id, watch_url};

const READ_TIMEOUT: Duration = Duration::from_secs(35);

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum PageResult {
    Pending,
    Missing,
    Ready { segments: Vec<TranscriptSegment> },
    TooLarge,
}

pub(crate) async fn read_transcript(
    app: &AppHandle,
    id: &str,
) -> Result<Vec<TranscriptSegment>, String> {
    if !is_video_id(id) {
        return Err("无效的 YouTube 视频 ID。".into());
    }
    let url = tauri::Url::parse(&watch_url(id)).map_err(webview_error)?;
    let label = format!("youtube-transcript-{}", uuid::Uuid::new_v4().simple());
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .visible(false)
        .focused(false)
        .incognito(true)
        .inner_size(1150., 800.)
        .on_navigation(|url| {
            url.as_str() == "about:blank"
                || (url.scheme() == "https" && url.host_str() == Some(HOST) && url.port().is_none())
        })
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .initialization_script(
            "document.addEventListener('play', ({target}) => {
                if (target instanceof HTMLMediaElement) target.pause();
             }, true);",
        )
        .build()
        .map_err(webview_error)?;

    let script = format!("({})(\"{id}\")", include_str!("read-transcript.js"));
    let result = timeout(READ_TIMEOUT, poll_page(&window, script)).await;
    // The remote page stays open only while reading the transcript.
    let _ = window.destroy();
    result.map_err(|_| "暂时无法读取 YouTube 文字稿，请稍后重试。".to_owned())?
}

async fn poll_page(
    window: &WebviewWindow,
    script: String,
) -> Result<Vec<TranscriptSegment>, String> {
    loop {
        sleep(Duration::from_millis(500)).await;
        let (sender, mut receiver) = mpsc::channel(1);
        window
            .eval_with_callback(script.clone(), move |value| {
                let _ = sender.try_send(value);
            })
            .map_err(webview_error)?;
        if let Ok(Some(value)) = timeout(Duration::from_secs(3), receiver.recv()).await {
            if value.len() > 16 * 1024 * 1024 {
                return Err("YouTube 文字稿超出大小限制。".into());
            }
            match serde_json::from_str::<PageResult>(&value) {
                Ok(PageResult::Ready { segments }) if !segments.is_empty() => return Ok(segments),
                Ok(PageResult::Missing) => return Ok(Vec::new()),
                Ok(PageResult::TooLarge) => return Err("YouTube 文字稿超出大小限制。".into()),
                _ => {}
            }
        }
    }
}

fn webview_error(error: impl std::fmt::Display) -> String {
    format!("无法读取 YouTube 文字稿：{error}")
}

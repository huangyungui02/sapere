mod channel;
mod player;
mod transcript;

use std::time::Duration;

use dom_query::Document;
use reqwest::{Client, Url, redirect::Policy};
use serde::Serialize;
use serde_json::Value;
use surrealdb::types::SurrealValue;

use crate::podcast::TranscriptSegment;

pub(crate) use channel::fetch_channel_avatar;
pub(crate) use player::YoutubePlayer;
pub(crate) use transcript::read_transcript;

const HOST: &str = "www.youtube.com";
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(crate) struct YoutubeVideo {
    pub(crate) video_id: String,
    pub(crate) title: String,
    pub(crate) channel: String,
    pub(crate) channel_id: String,
    pub(crate) channel_avatar_url: Option<String>,
    pub(crate) description: String,
    pub(crate) transcript: Option<Vec<TranscriptSegment>>,
    pub(crate) summary: Option<String>,
}

pub(crate) fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn is_channel_id(id: &str) -> bool {
    id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub(crate) fn video_id(input: &str) -> Result<String, String> {
    const ERROR: &str = "请粘贴有效的 YouTube 视频链接。";
    let url = Url::parse(input.trim()).map_err(|_| ERROR)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(ERROR.into());
    }
    let path = url.path().trim_end_matches('/');
    let id = match url.host_str() {
        Some("youtu.be") => path.strip_prefix('/').map(str::to_owned),
        Some("youtube.com" | HOST | "m.youtube.com") => {
            if path == "/watch" {
                url.query_pairs()
                    .find(|(key, _)| key == "v")
                    .map(|(_, value)| value.into_owned())
            } else {
                ["/shorts/", "/live/", "/embed/"]
                    .iter()
                    .find_map(|prefix| path.strip_prefix(prefix))
                    .map(str::to_owned)
            }
        }
        _ => None,
    };
    id.filter(|id| is_video_id(id)).ok_or_else(|| ERROR.into())
}

pub(crate) fn watch_url(id: &str) -> String {
    format!("https://{HOST}/watch?v={id}")
}

pub(crate) async fn fetch(id: String) -> Result<YoutubeVideo, String> {
    let page = fetch_page(&watch_url(&id), Duration::from_secs(20), Policy::none()).await?;
    parse_video(id, &page)
}

async fn fetch_page(url: &str, timeout: Duration, redirects: Policy) -> Result<String, String> {
    let client = Client::builder()
        .timeout(timeout)
        .redirect(redirects)
        .user_agent("Sapere")
        .build()
        .map_err(|error| format!("无法连接 YouTube：{error}"))?;
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| format!("无法读取 YouTube 页面：{error}"))?;
    let mut page = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "读取 YouTube 视频页面时连接中断。")?
    {
        if page.len() + chunk.len() > MAX_PAGE_BYTES {
            return Err("YouTube 页面超出大小限制。".into());
        }
        page.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&page).into_owned())
}

fn parse_video(id: String, page: &str) -> Result<YoutubeVideo, String> {
    let doc = Document::from(page);
    // Parse just the initial JSON object, which is followed by JavaScript.
    let response = doc.select("script").nodes().iter().find_map(|script| {
        let text = script.text();
        let (_, json) = text.split_once("var ytInitialPlayerResponse =")?;
        serde_json::Deserializer::from_str(json)
            .into_iter::<Value>()
            .next()?
            .ok()
    });
    let details = response.as_ref().and_then(|response| {
        let details = response.get("videoDetails")?;
        (details["videoId"].as_str() == Some(id.as_str())).then_some(details)
    });
    let meta = |selector: &str| {
        doc.select_single(selector)
            .attr("content")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let matching_meta = doc
        .select_single("link[rel='canonical']")
        .attr("href")
        .and_then(|href| video_id(&href).ok())
        .as_deref()
        == Some(id.as_str());
    let page_meta = |selector: &str| matching_meta.then(|| meta(selector)).flatten();
    let field = |name: &str| {
        details
            .and_then(|details| details[name].as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };

    let title = field("title").or_else(|| page_meta("meta[property='og:title']"));
    let channel = field("author").or_else(|| {
        matching_meta
            .then(|| {
                doc.select_single("[itemprop='author'] [itemprop='name']")
                    .attr("content")
                    .map(|value| value.trim().to_owned())
                    .filter(|value| !value.is_empty())
            })
            .flatten()
    });
    let (Some(title), Some(channel)) = (title, channel) else {
        return Err("无法从 YouTube 读取视频标题和频道。请确认视频可公开访问后重试。".into());
    };
    let channel_id = field("channelId")
        .filter(|id| is_channel_id(id))
        .or_else(|| page_meta("meta[itemprop='channelId']").filter(|id| is_channel_id(id)))
        .or_else(|| {
            if !matching_meta {
                return None;
            }
            let href = doc
                .select_single("[itemprop='author'] [itemprop='url']")
                .attr("href")?;
            let url = Url::parse(&watch_url(&id)).ok()?.join(&href).ok()?;
            if !matches!(url.scheme(), "http" | "https")
                || !matches!(url.host_str(), Some(HOST | "youtube.com"))
            {
                return None;
            }
            let id = url.path().trim_end_matches('/').strip_prefix("/channel/")?;
            is_channel_id(id).then(|| id.to_owned())
        })
        .ok_or("无法识别该视频所属的 YouTube 频道。")?;
    let description = details
        .and_then(|details| details["shortDescription"].as_str())
        .map(|description| description.trim().to_owned())
        .or_else(|| page_meta("meta[property='og:description']"))
        .unwrap_or_default();

    Ok(YoutubeVideo {
        video_id: id,
        title,
        channel,
        channel_id,
        channel_avatar_url: None,
        description,
        transcript: None,
        summary: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_the_same_video_id_from_supported_urls() {
        let id = "M7lc1UVf-VE";
        for url in [
            format!("https://www.youtube.com/watch?v={id}&list=PLx"),
            format!("https://youtu.be/{id}?si=test"),
            format!("https://m.youtube.com/shorts/{id}"),
            format!("https://youtube.com/live/{id}"),
            format!("https://youtube.com/embed/{id}"),
        ] {
            assert_eq!(video_id(&url).unwrap(), id);
        }
        for url in [
            format!("https://www.youtube.com.example.org/watch?v={id}"),
            format!("https://youtu.be/{id}/other"),
            "https://www.youtube.com/playlist?list=PLx".into(),
            "https://www.youtube.com/watch?v=short".into(),
        ] {
            assert!(video_id(&url).is_err(), "{url}");
        }
    }

    #[test]
    fn reads_full_description_and_preserves_line_breaks() {
        let id = "M7lc1UVf-VE";
        let page = r#"
            <meta property="og:description" content="摘要">
            <script>var ytInitialPlayerResponse = {
                "videoDetails":{"videoId":"M7lc1UVf-VE","title":"示例","author":"频道",
                "channelId":"UCabcdefghijklmnopqrstuv",
                "shortDescription":"完整简介\n第二行"}
            }; someOtherScript();</script>"#;
        let video = parse_video(id.into(), page).unwrap();
        assert_eq!(video.title, "示例");
        assert_eq!(video.channel, "频道");
        assert_eq!(video.channel_id, "UCabcdefghijklmnopqrstuv");
        assert_eq!(video.description, "完整简介\n第二行");
        assert!(parse_video("dQw4w9WgXcQ".into(), page).is_err());
        let no_channel_id = page.replace("UCabcdefghijklmnopqrstuv", "");
        assert!(matches!(
            parse_video(id.into(), &no_channel_id),
            Err(error) if error.contains("无法识别该视频所属的 YouTube 频道")
        ));
    }

    #[test]
    fn falls_back_to_verified_watch_page_metadata() {
        let page = r#"
            <link rel="canonical" href="https://www.youtube.com/watch?v=M7lc1UVf-VE">
            <meta property="og:title" content="示例">
            <meta property="og:description" content="页面简介">
            <span itemprop="author">
                <link itemprop="name" content="频道">
                <link itemprop="url" href="http://www.youtube.com/channel/UCabcdefghijklmnopqrstuv">
            </span>"#;
        let video = parse_video("M7lc1UVf-VE".into(), page).unwrap();
        assert_eq!(video.title, "示例");
        assert_eq!(video.channel, "频道");
        assert_eq!(video.channel_id, "UCabcdefghijklmnopqrstuv");
        assert_eq!(video.description, "页面简介");
        assert!(parse_video("dQw4w9WgXcQ".into(), page).is_err());
    }
}

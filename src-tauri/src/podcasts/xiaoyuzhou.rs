use std::{
    io::{Seek, SeekFrom},
    path::Path,
    time::{Duration, Instant},
};

use dom_query::Document;
use reqwest::{Client, StatusCode, Url, header::CONTENT_TYPE, redirect::Policy};
use tokio::io::AsyncWriteExt;

use crate::ai::AudioFile;
use serde_json::Value;

const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
const PAGE_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) struct Episode {
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub cover_url: Option<String>,
    pub published_at: Option<String>,
    pub show: Show,
    audio_url: Url,
    format: AudioFormat,
}

pub(crate) struct Show {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub cover_url: Option<String>,
}

impl Episode {
    pub fn audio_url(&self) -> &str {
        self.audio_url.as_str()
    }

    pub fn audio_extension(&self) -> &'static str {
        self.format.extension()
    }
}

pub(crate) fn episode_url(input: &str) -> Result<Url, String> {
    let invalid = || "请输入小宇宙的公开单集链接（/episode/…）。".to_owned();
    let url = Url::parse(input.trim()).map_err(|_| invalid())?;
    if !is_episode_site(&url) {
        return Err(invalid());
    }
    let id = url
        .path()
        .strip_prefix("/episode/")
        .unwrap_or_default()
        .trim_end_matches('/');
    if !is_episode_id(id) {
        return Err(invalid());
    }
    Url::parse(&source_url(&id.to_ascii_lowercase())).map_err(|_| invalid())
}

pub(crate) fn is_episode_id(id: &str) -> bool {
    id.len() == 24 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn source_url(id: &str) -> String {
    format!("https://www.xiaoyuzhoufm.com/episode/{id}")
}

fn is_https(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_episode_site(url: &Url) -> bool {
    is_https(url)
        && matches!(
            url.host_str(),
            Some("xiaoyuzhoufm.com" | "www.xiaoyuzhoufm.com")
        )
}

fn is_audio_cdn(url: &Url) -> bool {
    is_https(url)
        && url
            .host_str()
            .is_some_and(|host| host == "xyzcdn.net" || host.ends_with(".xyzcdn.net"))
}

pub(crate) fn podcast_client() -> Result<Client, String> {
    Client::builder()
        .user_agent("Sapere")
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(PAGE_TIMEOUT)
        .redirect(Policy::custom(|attempt| {
            let from_page = attempt.previous().first().is_some_and(is_episode_site);
            let allowed = if from_page {
                is_episode_site(attempt.url())
            } else {
                is_audio_cdn(attempt.url())
            };
            if allowed && attempt.previous().len() <= 5 {
                attempt.follow()
            } else {
                attempt.error("unexpected Xiaoyuzhou redirect")
            }
        }))
        .build()
        .map_err(|error| format!("无法连接小宇宙：{error}"))
}

pub(crate) async fn fetch_episode(client: &Client, url: Url) -> Result<Episode, String> {
    let mut response = client
        .get(url)
        .timeout(PAGE_TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| format!("无法读取小宇宙单集：{error}"))?;
    let mut page = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "读取小宇宙单集时连接中断。")?
    {
        if page.len() + chunk.len() > MAX_PAGE_BYTES {
            return Err("小宇宙单集页面超出大小限制。".into());
        }
        page.extend_from_slice(&chunk);
    }
    parse_episode(&String::from_utf8_lossy(&page))
}

fn parse_episode(page: &str) -> Result<Episode, String> {
    let doc = Document::from(page);
    let script = doc.select_single("script#__NEXT_DATA__").text();
    let metadata = serde_json::from_str::<Value>(&script).ok();
    let episode = metadata
        .as_ref()
        .and_then(|data| data.pointer("/props/pageProps/episode"));
    if episode.is_some_and(|data| data["isPrivateMedia"] == true || data["payType"] == "PAID") {
        return Err("这期节目需要登录或付费，无法提取公开音频。".into());
    }

    let og_audio = doc
        .select_single("meta[property='og:audio']")
        .attr("content");
    let enclosure = episode.and_then(|data| data.pointer("/enclosure/url")?.as_str());
    let (audio_url, format) = [og_audio.as_deref(), enclosure]
        .into_iter()
        .flatten()
        .filter_map(|value| Url::parse(value.trim()).ok())
        .filter(is_audio_cdn)
        .find_map(|url| AudioFormat::from_url(&url).map(|format| (url, format)))
        .ok_or("这期单集没有可下载的小宇宙 M4A 或 MP3 音频。")?;
    let og_title = doc
        .select_single("meta[property='og:title']")
        .attr("content");
    let title = [
        og_title.as_deref(),
        episode.and_then(|data| data["title"].as_str()),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .find(|title| !title.is_empty())
    .unwrap_or("播客单集");
    let field = |path| {
        episode?
            .pointer(path)?
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    let show_link = doc.select_single("a[href^='/podcast/']");
    let show_href = show_link.attr("href");
    let show_link_title = show_link.text();
    let show_id = [
        field("/podcast/pid"),
        field("/pid"),
        show_href
            .as_deref()
            .and_then(|href| href.strip_prefix("/podcast/"))
            .and_then(|path| path.split(['/', '?', '#']).next()),
    ]
    .into_iter()
    .flatten()
    .find(|id| is_episode_id(id))
    .ok_or("无法从单集页面识别所属播客节目。")?;
    let show_title = field("/podcast/title")
        .or_else(|| {
            let title = show_link_title.trim();
            (!title.is_empty()).then_some(title)
        })
        .ok_or("小宇宙单集页面缺少节目名。")?;
    let cover = |value: &str| {
        Url::parse(value)
            .ok()
            .filter(is_https)
            .map(|url| url.to_string())
    };
    let description = field("/description")
        .map(str::to_owned)
        .or_else(|| {
            let notes = Document::from(field("/shownotes")?);
            let text = notes.select_single("body").text();
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        })
        .or_else(|| {
            let meta = doc
                .select_single("meta[property='og:description']")
                .attr("content")?;
            let text = meta.trim();
            (!text.is_empty()).then(|| text.to_owned())
        });
    let og_image = doc
        .select_single("meta[property='og:image']")
        .attr("content");
    let show_cover = field("/podcast/image/picUrl").and_then(cover);
    let cover_url = [field("/image/picUrl"), og_image.as_deref()]
        .into_iter()
        .flatten()
        .find_map(|value| cover(value.trim()))
        .filter(|value| Some(value) != show_cover.as_ref());
    Ok(Episode {
        title: title.to_owned(),
        author: field("/author").map(str::to_owned),
        description,
        cover_url,
        published_at: field("/pubDate").map(str::to_owned),
        show: Show {
            id: show_id.to_ascii_lowercase(),
            title: show_title.to_owned(),
            author: field("/podcast/author").map(str::to_owned),
            description: field("/podcast/description").map(str::to_owned),
            cover_url: show_cover,
        },
        audio_url,
        format,
    })
}

pub(super) fn audio_source(audio_url: &str, extension: &str) -> Result<AudioSource, String> {
    let url = Url::parse(audio_url).map_err(|_| "无效的播客音频地址。".to_owned())?;
    if !is_audio_cdn(&url) {
        return Err("不支持的播客音频来源地址。".into());
    }
    let format = AudioFormat::from_extension(extension)
        .or_else(|| AudioFormat::from_url(&url))
        .ok_or("不支持的播客音频格式。")?;
    Ok(AudioSource { url, format })
}

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

pub(super) struct AudioSource {
    pub(super) url: Url,
    format: AudioFormat,
}

impl AudioSource {
    pub(super) async fn download(
        &self,
        mut report: impl FnMut(u64, Option<u64>),
    ) -> Result<AudioFile, String> {
        report(0, None);
        let mut response = podcast_client()?
            .get(self.url.clone())
            .send()
            .await
            .map_err(|error| format!("无法下载音频：{error}"))?;
        if response.status() != StatusCode::OK {
            return Err(format!(
                "音频下载失败（HTTP {}）。",
                response.status().as_u16()
            ));
        }
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        if !self.format.accepts_content_type(content_type) {
            return Err("音频地址返回了与文件格式不符的内容。".into());
        }
        let total = response.content_length();
        report(0, total);
        let temp =
            tempfile::tempfile().map_err(|error| format!("无法创建临时音频文件：{error}"))?;
        let mut file = tokio::fs::File::from_std(temp);
        let mut bytes = 0;
        let mut last_report = Instant::now();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "音频下载中断，请重试。")?
        {
            file.write_all(&chunk)
                .await
                .map_err(|error| format!("无法写入音频：{error}"))?;
            bytes += chunk.len() as u64;
            if last_report.elapsed() >= PROGRESS_INTERVAL {
                report(bytes, total);
                last_report = Instant::now();
            }
        }
        if bytes == 0 || total.is_some_and(|total| bytes != total) {
            return Err("下载的音频不完整，请重试。".into());
        }
        report(bytes, total);
        file.flush()
            .await
            .map_err(|error| format!("无法写入音频：{error}"))?;
        let mut std_file = file.into_std().await;
        std_file
            .seek(SeekFrom::Start(0))
            .map_err(|error| format!("无法重置临时音频位置：{error}"))?;
        let mime_type = match self.format {
            AudioFormat::M4a => "audio/m4a",
            AudioFormat::Mp3 => "audio/mp3",
        };
        Ok(AudioFile {
            file: std_file,
            mime_type,
            filename: format!("sapere_podcast.{}", self.format.extension()),
        })
    }
}

#[derive(Clone, Copy)]
enum AudioFormat {
    M4a,
    Mp3,
}

impl AudioFormat {
    fn from_url(url: &Url) -> Option<Self> {
        let extension = Path::new(url.path()).extension()?.to_str()?;
        match extension.to_ascii_lowercase().as_str() {
            "m4a" => Some(Self::M4a),
            "mp3" => Some(Self::Mp3),
            _ => None,
        }
    }

    fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "m4a" => Some(Self::M4a),
            "mp3" => Some(Self::Mp3),
            _ => None,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::M4a => "m4a",
            Self::Mp3 => "mp3",
        }
    }

    fn accepts_content_type(self, content_type: &str) -> bool {
        let mime = content_type.split(';').next().unwrap_or_default().trim();
        match self {
            Self::M4a => matches!(mime, "audio/mp4" | "audio/m4a" | "audio/x-m4a"),
            Self::Mp3 => matches!(mime, "audio/mpeg" | "audio/mp3"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_an_episode_share_link() {
        let id = "6b0e25198006ecbdc5ffe607";
        let url = episode_url(&format!(
            " https://xiaoyuzhoufm.com/episode/{id}/?s=share#t=5 "
        ))
        .unwrap();
        assert_eq!(
            url.as_str(),
            format!("https://www.xiaoyuzhoufm.com/episode/{id}")
        );
        assert!(episode_url(&format!("https://www.xiaoyuzhoufm.com/podcast/{id}")).is_err());
        assert!(
            episode_url(&format!(
                "https://xiaoyuzhoufm.com.example.org/episode/{id}"
            ))
            .is_err()
        );
    }

    #[test]
    fn prefers_the_public_audio_track_on_a_video_episode() {
        let episode = parse_episode(
            r#"
            <meta content="张国伟 &amp; 罗永浩" property="og:title">
            <meta property="og:video" content="https://media.xyzcdn.net/video.mp4">
            <meta property="og:audio" content="https://media.xyzcdn.net/audio.m4a?a=1&amp;b=2">
            <a href="/podcast/5e4ee557418a84a0466737b7">所属节目</a>
        "#,
        )
        .unwrap();
        assert_eq!(episode.title, "张国伟 & 罗永浩");
        assert_eq!(
            episode.audio_url.as_str(),
            "https://media.xyzcdn.net/audio.m4a?a=1&b=2"
        );
        assert_eq!(episode.format.extension(), "m4a");
    }

    #[test]
    fn falls_back_to_the_enclosure_for_public_episodes() {
        let page = r#"
            <meta property="og:audio" content="https://media.xyzcdn.net.example.org/audio.mp3">
            <script id="__NEXT_DATA__" type="application/json">
                {"props":{"pageProps":{"episode":{"title":"节目","isPrivateMedia":false,
                    "podcast":{"pid":"5e4ee557418a84a0466737b7","title":"播客","author":"主播",
                        "description":"节目介绍"},"description":"单集介绍","pubDate":"2026-12-01T08:00:00.000Z",
                    "enclosure":{"url":"https://media.xyzcdn.net/audio.mp3"}}}}}
            </script>
        "#;
        let episode = parse_episode(page).unwrap();
        assert_eq!(episode.title, "节目");
        assert_eq!(episode.show.author.as_deref(), Some("主播"));
        assert_eq!(episode.show.id, "5e4ee557418a84a0466737b7");
        assert_eq!(episode.show.title, "播客");
        assert_eq!(episode.show.description.as_deref(), Some("节目介绍"));
        assert_eq!(episode.description.as_deref(), Some("单集介绍"));
        assert_eq!(
            episode.audio_url.as_str(),
            "https://media.xyzcdn.net/audio.mp3"
        );
        assert!(parse_episode(&page.replace("false", "true")).is_err());
    }
}

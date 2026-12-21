use std::time::Duration;

use dom_query::Document;
use reqwest::{Url, redirect::Policy};
use serde_json::Value;

use super::video::{HOST, fetch_page, is_channel_id};

pub(crate) async fn fetch_channel_avatar(channel_id: &str) -> Option<String> {
    if !is_channel_id(channel_id) {
        return None;
    }
    let url = format!("https://{HOST}/channel/{channel_id}");
    let redirects = Policy::custom(|attempt| {
        if attempt.previous().len() < 3
            && attempt.url().scheme() == "https"
            && attempt.url().host_str() == Some(HOST)
        {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    let page = fetch_page(&url, Duration::from_secs(6), redirects)
        .await
        .ok()?;
    parse_channel_avatar(&page)
}

fn parse_channel_avatar(page: &str) -> Option<String> {
    let doc = Document::from(page);
    let data = doc.select("script").nodes().iter().find_map(|script| {
        let text = script.text();
        let (_, json) = text.split_once("var ytInitialData =")?;
        serde_json::Deserializer::from_str(json)
            .into_iter::<Value>()
            .next()?
            .ok()
    });
    data.as_ref()
        .and_then(|data| data.pointer("/metadata/channelMetadataRenderer/avatar/thumbnails"))
        .and_then(Value::as_array)
        .and_then(|images| {
            images
                .iter()
                .rev()
                .find_map(|image| image["url"].as_str().and_then(avatar_url))
        })
        .or_else(|| {
            doc.select_single("meta[property='og:image']")
                .attr("content")
                .as_deref()
                .and_then(avatar_url)
        })
}

fn avatar_url(value: &str) -> Option<String> {
    let url = if value.starts_with("//") {
        Url::parse(&format!("https:{value}")).ok()?
    } else {
        Url::parse(value).ok()?
    };
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some("yt3.googleusercontent.com" | "yt3.ggpht.com" | "yt3.ytimg.com")
        ))
    .then(|| url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_channel_avatar_from_public_channel_metadata() {
        let page = r#"
            <meta property="og:image" content="https://yt3.ggpht.com/social-image">
            <script>var ytInitialData = {
                "metadata":{"channelMetadataRenderer":{"avatar":{"thumbnails":[
                    {"url":"//yt3.googleusercontent.com/channel-avatar"}
                ]}}}
            };</script>"#;
        assert_eq!(
            parse_channel_avatar(page).as_deref(),
            Some("https://yt3.googleusercontent.com/channel-avatar")
        );
        let page = r#"<meta property="og:image" content="https://yt3.ggpht.com/channel-avatar">"#;
        assert_eq!(
            parse_channel_avatar(page).as_deref(),
            Some("https://yt3.ggpht.com/channel-avatar")
        );
        let page = r#"<meta property="og:image" content="https://i.ytimg.com/video-thumbnail">"#;
        assert_eq!(parse_channel_avatar(page), None);
    }
}

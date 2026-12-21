use std::{convert::Infallible, future::ready, net::Ipv4Addr, sync::Arc, time::Duration};

use http_body_util::Full;
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use tokio::{
    net::TcpListener,
    sync::{OnceCell, Semaphore},
    time::{sleep, timeout},
};

use super::video::{HOST, is_video_id};

#[derive(Default)]
pub(crate) struct YoutubePlayer(OnceCell<Arc<PlayerPage>>);

impl YoutubePlayer {
    pub(crate) async fn url(&self, id: &str, app_id: &str) -> Result<String, String> {
        if !is_video_id(id) {
            return Err("无效的 YouTube 视频 ID。".into());
        }
        let page = self
            .0
            .get_or_try_init(|| PlayerPage::start(app_id))
            .await
            .map_err(|error| format!("无法打开 YouTube 播放器：{error}"))?;

        Ok(format!("http://{}/{}/{id}", page.address, page.token))
    }
}

struct PlayerPage {
    address: String,
    token: String,
    app_origin: String,
}

impl PlayerPage {
    async fn start(app_id: &str) -> std::io::Result<Arc<Self>> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let page = Arc::new(Self {
            address: listener.local_addr()?.to_string(),
            token: uuid::Uuid::new_v4().simple().to_string(),
            app_origin: format!("https://{app_id}/"),
        });
        tauri::async_runtime::spawn(page.clone().serve(listener));
        Ok(page)
    }

    async fn serve(self: Arc<Self>, listener: TcpListener) {
        let connections = Arc::new(Semaphore::new(16));
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                sleep(Duration::from_millis(100)).await;
                continue;
            };
            let Ok(permit) = connections.clone().try_acquire_owned() else {
                continue;
            };
            let page = self.clone();
            tauri::async_runtime::spawn(async move {
                let _permit = permit;
                let connection = http1::Builder::new().keep_alive(false).serve_connection(
                    TokioIo::new(stream),
                    service_fn(|request| ready(Ok::<_, Infallible>(page.respond(&request)))),
                );
                let _ = timeout(Duration::from_secs(5), connection).await;
            });
        }
    }

    fn respond(&self, request: &Request<Incoming>) -> Response<Full<Bytes>> {
        let id = request
            .uri()
            .path()
            .strip_prefix('/')
            .and_then(|path| path.split_once('/'))
            .filter(|(token, id)| *token == self.token && is_video_id(id))
            .map(|(_, id)| id);
        let host = request
            .headers()
            .get(header::HOST)
            .and_then(|host| host.to_str().ok());

        if request.method() == Method::GET
            && host == Some(self.address.as_str())
            && let Some(id) = id
        {
            return self.response(StatusCode::OK, self.html(id));
        }
        self.response(StatusCode::NOT_FOUND, String::new())
    }

    fn response(&self, status: StatusCode, body: String) -> Response<Full<Bytes>> {
        Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::REFERRER_POLICY, "strict-origin-when-cross-origin")
            .header(
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'; frame-src https://www.youtube.com; base-uri 'none'; form-action 'none'",
            )
            .body(Full::new(Bytes::from(body)))
            .expect("constant player response headers")
    }

    fn html(&self, id: &str) -> String {
        // A loopback document gives the embed an HTTP Referer even when Sapere
        // itself runs on Tauri's custom scheme. Video traffic goes to YouTube.
        let mut query = tauri::Url::parse(&format!("https://{HOST}/embed/{id}"))
            .expect("validated YouTube video ID");
        query
            .query_pairs_mut()
            .append_pair("autoplay", "1")
            .append_pair("widget_referrer", &self.app_origin);
        let embed = query.as_str().replace('&', "&amp;");
        format!(
            r#"<!doctype html>
<html><head><meta charset="utf-8">
<style>html,body{{margin:0;height:100%;background:#000}}iframe{{display:block;width:100%;height:100%;border:0}}</style>
</head><body>
<iframe src="{embed}" title="YouTube" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe>
</body></html>"#
        )
    }
}

use std::path::{Path, PathBuf};

use axum::{
    Router,
    extract::{Path as RoutePath, Request, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use tokio::{net::TcpListener, sync::OnceCell};
use tower_http::services::ServeFile;
use uuid::Uuid;

use crate::xiaoyuzhou::is_episode_id;

pub(crate) struct PodcastAudio {
    pub directory: PathBuf,
    server: OnceCell<String>,
}

impl PodcastAudio {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            server: OnceCell::new(),
        }
    }

    pub async fn url(&self, filename: &str) -> Result<String, String> {
        // A loopback HTTP route supports WebView media seeking without reading whole files.
        let server = self
            .server
            .get_or_try_init(|| start_server(&self.directory))
            .await?;
        Ok(format!("{server}/{filename}"))
    }
}

async fn start_server(directory: &Path) -> Result<String, String> {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(|error| format!("无法启动本地播放器：{error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("无法读取本地播放器地址：{error}"))?;
    let token = Uuid::new_v4();
    let app = Router::new()
        .route(&format!("/{token}/{{filename}}"), get(serve_audio))
        .with_state(directory.to_path_buf());
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("本地播放器已停止：{error}");
        }
    });
    Ok(format!("http://{address}/{token}"))
}

async fn serve_audio(
    State(directory): State<PathBuf>,
    RoutePath(filename): RoutePath<String>,
    request: Request,
) -> impl IntoResponse {
    let Some((id, extension)) = filename.split_once('.') else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !is_episode_id(id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = match extension {
        "m4a" => "audio/mp4",
        "mp3" => "audio/mpeg",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let mime = mime.parse().expect("valid audio MIME type");
    match ServeFile::new_with_mime(directory.join(filename), &mime)
        .try_call(request)
        .await
    {
        Ok(response) => response.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::header,
    };

    use super::*;

    #[test]
    fn streams_only_the_requested_range_from_cached_audio() {
        let cache = tempfile::tempdir().unwrap();
        let filename = "6b0e25198006ecbdc5ffe607.m4a";
        std::fs::write(cache.path().join(filename), b"0123456789").unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let request = axum::http::Request::builder()
                    .header(header::RANGE, "bytes=2-5")
                    .body(Body::empty())
                    .unwrap();
                let response = serve_audio(
                    State(cache.path().to_path_buf()),
                    RoutePath(filename.to_owned()),
                    request,
                )
                .await
                .into_response();
                assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
                assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 2-5/10");
                assert_eq!(response.headers()[header::CONTENT_TYPE], "audio/mp4");
                assert_eq!(
                    &to_bytes(response.into_body(), 10).await.unwrap()[..],
                    b"2345"
                );
            });
    }
}

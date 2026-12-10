mod chapter_analysis;
mod chapters;
mod epub_toc;

mod library;
mod podcast_transcribe;
mod xiaoyuzhou;

use std::sync::Arc;

use library::{Book, BookPreview, Library, Podcast};
use podcast_transcribe::TranscribeProgress;
use tauri::{
    Manager, State,
    ipc::{Channel, InvokeBody, Request},
};

#[tauri::command]
async fn import_epub(
    request: Request<'_>,
    library: State<'_, Library>,
) -> Result<BookPreview, String> {
    let (bytes, filename) = read_epub_request(request)?;
    library
        .import(bytes, filename, chapter_analysis::plan_import)
        .await
}

#[tauri::command]
async fn list_books(library: State<'_, Library>) -> Result<Vec<Book>, String> {
    library.list().await
}

#[tauri::command]
async fn list_podcasts(library: State<'_, Library>) -> Result<Vec<Podcast>, String> {
    library.list_podcasts().await
}

#[tauri::command]
async fn import_podcast(url: String, library: State<'_, Library>) -> Result<Podcast, String> {
    library.import_podcast(&url).await
}

#[tauri::command]
async fn open_podcast(episode_id: String, library: State<'_, Library>) -> Result<Podcast, String> {
    library.open_podcast(&episode_id).await
}

#[tauri::command]
async fn transcribe_podcast(
    episode_id: String,
    progress: Channel<TranscribeProgress>,
    library: State<'_, Library>,
) -> Result<Podcast, String> {
    let report = Arc::new(move |update| {
        let _ = progress.send(update);
    });
    library.transcribe_podcast(&episode_id, report).await
}

#[tauri::command]
async fn open_book(book_id: String, library: State<'_, Library>) -> Result<BookPreview, String> {
    library.get(&book_id).await
}

#[tauri::command]
async fn analyze_chapter(
    book_id: String,
    number: u32,
    library: State<'_, Library>,
) -> Result<chapter_analysis::ChapterAnalysis, String> {
    library.analyze_chapter(&book_id, number).await
}

#[tauri::command]
async fn summarize_book(book_id: String, library: State<'_, Library>) -> Result<String, String> {
    library.summarize_book(&book_id).await
}

#[tauri::command]
async fn delete_book(book_id: String, library: State<'_, Library>) -> Result<(), String> {
    library.delete(&book_id).await
}

fn read_epub_request(request: Request<'_>) -> Result<(Vec<u8>, String), String> {
    let filename = request
        .headers()
        .get("x-epub-filename")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            percent_encoding::percent_decode_str(value)
                .decode_utf8()
                .ok()
        })
        .filter(|name| name.to_ascii_lowercase().ends_with(".epub"))
        .ok_or_else(|| "请选择 EPUB 文件。".to_owned())?
        .into_owned();
    let unreadable = || "无法读取传入的 EPUB 文件。".to_owned();
    let too_large = || "请选择不超过 64 MB 的 EPUB 文件。".to_owned();
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) if bytes.len() <= chapters::MAX_EPUB_BYTES => bytes.clone(),
        InvokeBody::Raw(_) => return Err(too_large()),
        InvokeBody::Json(payload) => {
            // When the webview falls back to postMessage, Tauri sends bytes as a JSON array.
            let values = payload.as_array().ok_or_else(unreadable)?;
            if values.len() > chapters::MAX_EPUB_BYTES {
                return Err(too_large());
            }
            values
                .iter()
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|byte| u8::try_from(byte).ok())
                        .ok_or_else(unreadable)
                })
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok((bytes, filename))
}

fn application_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    // The embedded SurrealDB engine needs more stack than Tokio's default.
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(10 * 1024 * 1024)
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let runtime = application_runtime().expect("error starting the Sapere runtime");
    tauri::async_runtime::set(runtime.handle().clone());
    tauri::Builder::default()
        .setup(|app| {
            let dev = tauri::is_dev();
            let path = if dev {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name(".sapere-dev")
            } else {
                app.path().app_local_data_dir()?
            };
            app.asset_protocol_scope()
                .allow_directory(path.join("books"), true)?;
            let open = tauri::async_runtime::spawn(async move { Library::open(&path, dev).await });
            let library = tauri::async_runtime::block_on(open)?.map_err(std::io::Error::other)?;
            app.manage(library);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            import_epub,
            import_podcast,
            list_podcasts,
            open_podcast,
            transcribe_podcast,
            list_books,
            open_book,
            analyze_chapter,
            summarize_book,
            delete_book
        ])
        .build(tauri::generate_context!())
        .expect("error building Sapere")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let app = app.clone();
                let shutdown =
                    tauri::async_runtime::spawn(
                        async move { app.state::<Library>().shutdown().await },
                    );
                match tauri::async_runtime::block_on(shutdown) {
                    Ok(Ok(())) => (),
                    Ok(Err(error)) => eprintln!("{error}"),
                    Err(error) => eprintln!("{error}"),
                }
            }
        });
}

#[cfg(test)]
mod tests;

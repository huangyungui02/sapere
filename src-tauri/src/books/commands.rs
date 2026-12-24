use tauri::{
    State,
    ipc::{InvokeBody, Request},
};

use crate::{db::Database, points::PointRetention, settings};

use super::{
    analysis, chapters,
    store::{self, BookListItem, BookPreview, BooksState},
};

#[tauri::command]
pub(crate) async fn import_epub(
    request: Request<'_>,
    db: State<'_, Database>,
    state: State<'_, BooksState>,
) -> Result<BookPreview, String> {
    let (bytes, filename) = read_epub_request(request)?;
    let model = settings::text_model(&db).await.ok();
    store::import(&db, &state, bytes, filename, |directory| async move {
        let model = model.ok_or_else(|| "offline".to_owned())?;
        analysis::plan_import(&model, directory).await
    })
    .await
}

#[tauri::command]
pub(crate) async fn list_books(db: State<'_, Database>) -> Result<Vec<BookListItem>, String> {
    store::list(&db).await
}

#[tauri::command]
pub(crate) async fn open_book(
    book_id: String,
    db: State<'_, Database>,
) -> Result<BookPreview, String> {
    store::get(&db, &book_id).await
}

#[tauri::command]
pub(crate) async fn delete_book(
    book_id: String,
    point_retention: PointRetention,
    db: State<'_, Database>,
) -> Result<(), String> {
    store::delete(&db, &book_id, point_retention).await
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

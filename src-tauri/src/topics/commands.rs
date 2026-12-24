use tauri::{State, ipc::Channel};

use crate::db::Database;

use super::{
    classification::{self, ClassificationResult, TopicsState},
    store::{self, Topic},
};

#[tauri::command]
pub(crate) async fn list_topics(db: State<'_, Database>) -> Result<Vec<Topic>, String> {
    store::list_topics(&db).await
}

#[tauri::command]
pub(crate) async fn classify_points(
    db: State<'_, Database>,
    state: State<'_, TopicsState>,
    on_progress: Channel<String>,
) -> Result<ClassificationResult, String> {
    classification::classify_points(&db, &state, |message| {
        let _ = on_progress.send(message.to_owned());
    })
    .await
}

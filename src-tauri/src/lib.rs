mod ai;
mod commands;
mod database;
mod epub;
mod podcast;
mod transcript;
mod youtube;

use database::Library;
use tauri::Manager;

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
        .manage(youtube::YoutubePlayer::default())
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
            commands::import_epub,
            commands::get_settings,
            commands::save_provider,
            commands::verify_provider,
            commands::save_model_preferences,
            commands::cancel_embedding_rebuild,
            commands::import_podcast,
            commands::list_podcasts,
            commands::import_youtube_video,
            commands::list_youtube_videos,
            commands::youtube_channel_avatar,
            commands::open_youtube_video,
            commands::delete_youtube_video,
            commands::youtube_player_url,
            commands::extract_youtube_transcript,
            commands::open_podcast,
            commands::open_episode,
            commands::extract_podcast,
            commands::delete_podcast,
            commands::delete_episode,
            commands::list_books,
            commands::open_book,
            commands::generate_summary,
            commands::extract_points,
            commands::add_point,
            commands::delete_book,
            commands::list_points,
            commands::list_topics,
            commands::classify_points,
            commands::list_similar_points,
            commands::draft_point_merge,
            commands::save_point_merge,
            commands::delete_merged_point,
            commands::update_point_status,
            commands::delete_point,
            commands::get_point_source,
            commands::list_chat_models,
            commands::chat_point,
            commands::get_content_chat,
            commands::chat_with_content,
            commands::list_thoughts,
            commands::create_thought,
            commands::rename_thought,
            commands::delete_thought,
            commands::chat_thought,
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

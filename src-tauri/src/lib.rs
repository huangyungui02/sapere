mod ai;
mod books;
mod content;
mod db;
mod podcasts;
mod points;
mod settings;
mod thoughts;
mod topics;
mod transcript;
mod youtube;

use db::Database;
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
        .manage(books::BooksState::default())
        .manage(podcasts::PodcastsState::default())
        .manage(youtube::YoutubeState::default())
        .manage(youtube::YoutubePlayer::default())
        .manage(topics::TopicsState::default())
        .manage(settings::SettingsState::default())
        .setup(|app| {
            let dev = tauri::is_dev();
            let path = if dev {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name(".sapere-dev")
            } else {
                app.path().app_local_data_dir()?
            };
            app.asset_protocol_scope()
                .allow_directory(path.join("books"), true)?;
            let open = tauri::async_runtime::spawn(async move { Database::open(&path, dev).await });
            let database = tauri::async_runtime::block_on(open)?.map_err(std::io::Error::other)?;
            app.manage(database);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            books::commands::import_epub,
            books::commands::list_books,
            books::commands::open_book,
            books::commands::delete_book,
            settings::commands::get_settings,
            settings::commands::save_provider,
            settings::commands::verify_provider,
            settings::commands::save_model_preferences,
            settings::commands::cancel_embedding_rebuild,
            settings::commands::list_chat_models,
            podcasts::commands::import_podcast,
            podcasts::commands::list_podcasts,
            podcasts::commands::open_podcast,
            podcasts::commands::open_episode,
            podcasts::commands::extract_podcast,
            podcasts::commands::delete_podcast,
            podcasts::commands::delete_episode,
            youtube::commands::import_youtube_video,
            youtube::commands::list_youtube_videos,
            youtube::commands::youtube_channel_avatar,
            youtube::commands::open_youtube_video,
            youtube::commands::delete_youtube_video,
            youtube::commands::youtube_player_url,
            youtube::commands::extract_youtube_transcript,
            content::commands::generate_summary,
            content::commands::extract_points,
            content::commands::add_point,
            content::commands::get_content_chat,
            content::commands::chat_with_content,
            points::commands::list_points,
            points::commands::list_similar_points,
            points::commands::draft_point_merge,
            points::commands::save_point_merge,
            points::commands::delete_merged_point,
            points::commands::update_point_status,
            points::commands::delete_point,
            points::commands::get_point_source,
            points::commands::chat_point,
            topics::commands::list_topics,
            topics::commands::classify_points,
            thoughts::commands::list_thoughts,
            thoughts::commands::create_thought,
            thoughts::commands::rename_thought,
            thoughts::commands::delete_thought,
            thoughts::commands::chat_thought,
        ])
        .build(tauri::generate_context!())
        .expect("error building Sapere")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let app = app.clone();
                let shutdown =
                    tauri::async_runtime::spawn(
                        async move { app.state::<Database>().shutdown().await },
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

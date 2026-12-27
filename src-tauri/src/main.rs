// keeps windows from opening a console next to the app
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod logging;
mod mpv;
mod platform;
mod subtitle_sync;

use magnolia_core::Core;
use std::error::Error;
use std::sync::Arc;
use tauri::{App, Manager, RunEvent};

fn main() {
    #[cfg(target_os = "linux")]
    platform::linux::prepare_environment();
    logging::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::updates::Updater::default())
        .manage(subtitle_sync::SubtitleSync::default())
        .register_uri_scheme_protocol("saved-image", |app, request| {
            commands::downloads::serve_saved_image(&app, request.uri().path())
        })
        .setup(set_up)
        .invoke_handler(tauri::generate_handler![
            commands::downloads::complete_saved_images,
            commands::downloads::forget_next_episodes,
            commands::downloads::get_downloads,
            commands::downloads::get_saved_title,
            commands::downloads::get_unsaved_titles,
            commands::downloads::keep_downloads,
            commands::downloads::pause_downloads,
            commands::downloads::remove_downloads,
            commands::downloads::resume_downloads,
            commands::downloads::save_title,
            commands::downloads::set_offline,
            commands::downloads::start_downloads,
            commands::extensions::install_extension_from_path,
            commands::extensions::install_extension_from_url,
            commands::extensions::list_extensions,
            commands::extensions::remove_extension,
            commands::extensions::resolve_debrid_stream,
            commands::extensions::set_extension_enabled,
            commands::extensions::set_extension_field_values,
            commands::external::check_external_player,
            commands::external::open_external_url,
            commands::external::open_in_external_player,
            commands::library::check_is_anime,
            commands::library::clear_watch_history,
            commands::library::find_episode_groups,
            commands::library::get_episode_groups,
            commands::library::get_my_list,
            commands::library::get_resume_target,
            commands::library::get_settings,
            commands::library::get_subtitle_pick,
            commands::library::get_track_preference,
            commands::library::get_watch_history,
            commands::library::get_watch_progress,
            commands::library::record_watch_progress,
            commands::library::remove_watch_history_item,
            commands::library::save_settings,
            commands::library::save_subtitle_pick,
            commands::library::save_track_preference,
            commands::library::set_my_list,
            commands::library::set_watch_progress,
            commands::library::toggle_my_list_item,
            commands::player::add_subtitle_file,
            commands::player::get_scaling_mode,
            commands::player::get_video_renderer,
            commands::player::play_video,
            commands::player::seek_video,
            commands::player::select_track,
            commands::player::set_player_option,
            commands::player::stop_video,
            commands::player::set_paused,
            commands::search::cancel_torrent_search,
            commands::search::get_tracker_preference,
            commands::search::open_torrent_file,
            commands::search::parse_magnet_link,
            commands::search::parse_release_title,
            commands::search::search_torrents,
            commands::search::set_tracker_preference,
            commands::subtitles::clear_subtitle_pack,
            commands::subtitles::download_subtitle,
            commands::subtitles::find_subtitles,
            commands::subtitles::get_subtitle_pack_coverage,
            commands::subtitles::get_subtitle_pack_for_episode,
            commands::subtitles::import_subtitle_pack,
            commands::subtitles::remove_subtitle_pack_episode,
            commands::subtitles::start_subtitle_sync,
            commands::subtitles::stop_subtitle_sync,
            commands::torrents::assign_episode_torrents,
            commands::torrents::auto_assign_torrent_files,
            commands::torrents::get_all_torrent_selections,
            commands::torrents::get_saved_selection,
            commands::torrents::get_stream_error,
            commands::torrents::get_stream_stats,
            commands::torrents::get_stream_status,
            commands::torrents::get_streaming_client,
            commands::torrents::get_torrent_files,
            commands::torrents::get_playable_ranges,
            commands::torrents::plan_quick_play,
            commands::torrents::prepare_playback,
            commands::torrents::prepare_saved_playback,
            commands::torrents::prepare_stream,
            commands::torrents::remove_torrent_all_assignments,
            commands::torrents::save_torrent_selection,
            commands::torrents::warm_up_playback,
            commands::torrents::wipe_all_torrent_files,
            commands::updates::check_for_update,
            commands::updates::download_update,
            commands::updates::install_update,
            #[cfg(target_os = "windows")]
            commands::window::place_maximize_button,
            commands::window::set_mini_player_window,
            commands::window::set_traffic_lights_visible,
            logging::log_message,
        ])
        .build(tauri::generate_context!())
        .expect("the app couldn't start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let core = app.state::<Arc<Core>>();
                tauri::async_runtime::block_on(core.shut_down());
            }
        });
}

fn set_up(app: &mut App) -> Result<(), Box<dyn Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    if let Err(e) = logging::save_to(&data_dir.join("logs")) {
        log::warn!("this session's logs aren't saved: {e}");
    }

    let core = Arc::new(tauri::async_runtime::block_on(Core::new(data_dir.clone()))?);
    app.manage(core.clone());
    commands::downloads::run(app.handle().clone(), core.clone());
    tauri::async_runtime::spawn(async move { core.anime_list.ensure_fresh().await });

    let window = app.get_webview_window("main").ok_or("the main window is missing")?;
    #[cfg(target_os = "linux")]
    window.with_webview(|webview| platform::linux::disable_webkit_60fps_cap(&webview.inner()))?;
    app.manage(mpv::embed(&window, &data_dir)?);
    Ok(())
}

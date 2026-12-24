mod commands;
mod database;
mod discovery;
mod gaming_monitor;
mod gpu_info;
mod insights;
mod models;
mod network_rates;
mod obs_protocol;
mod process_monitor;
mod stream_studio;
mod system_info;

use crate::database::Database;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log::info!("ELQYRO native runtime initializing");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Info
                } else {
                    log::LevelFilter::Warn
                })
                .build(),
        )
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let database = Database::open(&app_data_dir.join("elqyro.sqlite"))
                .map_err(std::io::Error::other)?;
            let platform = system_info::platform_info();
            database
                .save_device_metadata(
                    &platform.architecture,
                    platform.operating_system_name.as_deref(),
                )
                .map_err(std::io::Error::other)?;
            app.manage(database);
            app.manage(stream_studio::StreamStudioManager::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_snapshot,
            commands::get_platform_info,
            commands::get_gpu_information,
            commands::get_gaming_dashboard,
            commands::get_stream_studio_settings,
            commands::connect_obs,
            commands::disconnect_obs,
            commands::get_stream_studio_snapshot,
            commands::start_obs_stream,
            commands::stop_obs_stream,
            commands::start_obs_recording,
            commands::stop_obs_recording,
            commands::pause_obs_recording,
            commands::resume_obs_recording,
            commands::switch_obs_scene,
            commands::get_obs_scene_sources,
            commands::set_obs_scene_source_enabled,
            commands::set_obs_input_muted,
            commands::set_obs_input_volume,
            commands::list_stream_profiles,
            commands::save_stream_profile,
            commands::delete_stream_profile,
            commands::get_monitoring_config,
            commands::save_monitoring_config,
            commands::refresh_applications,
            commands::refresh_games,
            commands::list_library_items,
            commands::add_custom_application,
            commands::add_custom_game_directory,
            commands::set_library_favorite,
            commands::launch_application,
            commands::get_smart_modes,
            commands::save_smart_mode,
            commands::run_smart_mode,
            commands::get_user_preferences,
            commands::save_user_preferences
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

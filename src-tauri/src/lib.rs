mod commands;
mod database;
mod discovery;
mod gaming_monitor;
mod gpu_info;
mod insights;
mod models;
mod network_rates;
mod process_monitor;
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
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_snapshot,
            commands::get_platform_info,
            commands::get_gpu_information,
            commands::get_gaming_dashboard,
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

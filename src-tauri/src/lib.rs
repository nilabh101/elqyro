mod commands;
mod gpu_info;
mod system_info;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log::info!("ELQYRO native runtime initializing");
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Info
                } else {
                    log::LevelFilter::Warn
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_system_snapshot,
            commands::get_platform_info,
            commands::get_gpu_information
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

use crate::database::Database;
use crate::discovery;
use crate::models::{
    DiscoveryResponse, GamingDashboard, LaunchResult, LaunchTarget, LibraryItem, LibraryKind,
    ModeRunOutcome, ModeRunReport, MonitoringConfig, SmartMode, UserPreferences,
};
use crate::system_info::{self, PlatformInfo, SystemSnapshot};
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

#[tauri::command]
pub fn get_system_snapshot() -> Result<SystemSnapshot, String> {
    system_info::snapshot().inspect_err(|error| log::error!("System snapshot failed: {error}"))
}

#[tauri::command]
pub fn get_platform_info() -> PlatformInfo {
    system_info::platform_info()
}

#[tauri::command]
pub fn get_gpu_information() -> crate::gpu_info::GpuInformation {
    crate::gpu_info::information()
}

#[tauri::command]
pub fn get_gaming_dashboard(database: State<'_, Database>) -> Result<GamingDashboard, String> {
    crate::gaming_monitor::snapshot(&database)
        .inspect_err(|error| log::error!("Gaming monitor update failed: {error}"))
}

#[tauri::command]
pub fn get_monitoring_config(database: State<'_, Database>) -> Result<MonitoringConfig, String> {
    database.monitoring_config()
}

#[tauri::command]
pub fn save_monitoring_config(
    config: MonitoringConfig,
    database: State<'_, Database>,
) -> Result<(), String> {
    database.save_monitoring_config(&config)
}

#[tauri::command]
pub fn refresh_applications(database: State<'_, Database>) -> Result<DiscoveryResponse, String> {
    let (items, warnings) = discovery::applications()?;
    database.replace_discovered_items(LibraryKind::Application, &items)?;
    Ok(DiscoveryResponse {
        items: database.list_items(LibraryKind::Application)?,
        warnings,
        refreshed_at_unix_ms: now_unix_ms()?,
    })
}

#[tauri::command]
pub fn refresh_games(database: State<'_, Database>) -> Result<DiscoveryResponse, String> {
    let custom_directories = database.custom_game_directories()?;
    let (items, warnings) = discovery::games(&custom_directories)?;
    database.replace_discovered_items(LibraryKind::Game, &items)?;
    Ok(DiscoveryResponse {
        items: database.list_items(LibraryKind::Game)?,
        warnings,
        refreshed_at_unix_ms: now_unix_ms()?,
    })
}

#[tauri::command]
pub fn list_library_items(
    kind: LibraryKind,
    database: State<'_, Database>,
) -> Result<Vec<LibraryItem>, String> {
    database.list_items(kind)
}

#[tauri::command]
pub fn add_custom_application(
    path: String,
    database: State<'_, Database>,
) -> Result<LibraryItem, String> {
    let item = discovery::custom_application(&path)?;
    database.add_custom_item(&item)?;
    Ok(item)
}

#[tauri::command]
pub fn add_custom_game_directory(
    path: String,
    database: State<'_, Database>,
) -> Result<Vec<LibraryItem>, String> {
    let canonical = discovery::canonical_directory(&path)?;
    let canonical_path = canonical.to_string_lossy().into_owned();
    let items = discovery::scan_custom_game_directory(&canonical_path)?;
    database.add_custom_game_directory(&canonical_path)?;
    for item in &items {
        database.add_custom_item(item)?;
    }
    Ok(items)
}

#[tauri::command]
pub fn set_library_favorite(
    item_id: String,
    favorite: bool,
    database: State<'_, Database>,
) -> Result<(), String> {
    database.set_favorite(&item_id, favorite)
}

#[tauri::command]
pub fn launch_application(
    item_id: String,
    database: State<'_, Database>,
) -> Result<LaunchResult, String> {
    let item = database
        .get_item(&item_id)?
        .ok_or_else(|| "The selected application is no longer in the library.".to_owned())?;
    launch_item(
        &item_id,
        required_launch_target(item.launch_target.as_ref())?,
    )
}

#[tauri::command]
pub fn get_smart_modes(database: State<'_, Database>) -> Result<Vec<SmartMode>, String> {
    database.list_smart_modes()
}

#[tauri::command]
pub fn save_smart_mode(
    mode_id: String,
    item_ids: Vec<String>,
    database: State<'_, Database>,
) -> Result<(), String> {
    if item_ids.len() > 20 {
        return Err("A Smart Mode can include at most 20 items.".to_owned());
    }
    let mut unique = std::collections::HashSet::new();
    for item_id in &item_ids {
        if !unique.insert(item_id) {
            return Err("A Smart Mode cannot contain duplicate items.".to_owned());
        }
        let item = database
            .get_item(item_id)?
            .ok_or_else(|| "A selected library item is no longer available.".to_owned())?;
        if !item.launchable {
            return Err(format!(
                "{} does not have a verified launch target.",
                item.name
            ));
        }
    }
    database.save_smart_mode(&mode_id, &item_ids)
}

#[tauri::command]
pub fn run_smart_mode(
    mode_id: String,
    database: State<'_, Database>,
) -> Result<ModeRunReport, String> {
    let mode = database
        .list_smart_modes()?
        .into_iter()
        .find(|mode| mode.id == mode_id)
        .ok_or_else(|| "The selected Smart Mode does not exist.".to_owned())?;
    if mode.item_ids.is_empty() {
        return Err("Configure at least one verified item for this mode first.".to_owned());
    }
    let mut outcomes = Vec::with_capacity(mode.item_ids.len());
    for item_id in mode.item_ids {
        match database
            .get_item(&item_id)?
            .ok_or_else(|| "A configured library item is no longer available.".to_owned())
            .and_then(|item| {
                launch_item(
                    &item_id,
                    required_launch_target(item.launch_target.as_ref())?,
                )
            }) {
            Ok(result) => outcomes.push(ModeRunOutcome {
                item_id,
                process_id: Some(result.process_id),
                error: None,
            }),
            Err(error) => outcomes.push(ModeRunOutcome {
                item_id,
                process_id: None,
                error: Some(error),
            }),
        }
    }
    Ok(ModeRunReport { mode_id, outcomes })
}

#[tauri::command]
pub fn get_user_preferences(database: State<'_, Database>) -> Result<UserPreferences, String> {
    database.load_preferences()
}

#[tauri::command]
pub fn save_user_preferences(
    preferences: UserPreferences,
    database: State<'_, Database>,
) -> Result<(), String> {
    if preferences
        .accent
        .as_deref()
        .is_some_and(|value| !["#a594ff", "#84b7ff", "#69dfb7", "#ff97b4"].contains(&value))
    {
        return Err("The selected accent color is not supported.".to_owned());
    }
    if preferences
        .layout
        .as_deref()
        .is_some_and(|value| !["Balanced", "Focus"].contains(&value))
    {
        return Err("The selected layout is not supported.".to_owned());
    }
    if preferences
        .game_view
        .as_deref()
        .is_some_and(|value| !["Grid", "List"].contains(&value))
    {
        return Err("The selected game-library view is not supported.".to_owned());
    }
    database.save_preferences(&preferences)
}

fn launch_item(item_id: &str, target: &LaunchTarget) -> Result<LaunchResult, String> {
    let child = match target {
        LaunchTarget::Executable { path } => {
            let executable = validate_executable(path)?;
            Command::new(executable)
                .spawn()
                .map_err(|error| format!("The application could not be started: {error}"))?
        }
        LaunchTarget::Steam { executable, app_id } => {
            let app_id = app_id
                .parse::<u32>()
                .map_err(|_| "The Steam application identifier is invalid.".to_owned())?;
            let executable = validate_executable(executable)?;
            Command::new(executable)
                .arg("-applaunch")
                .arg(app_id.to_string())
                .spawn()
                .map_err(|error| format!("Steam could not start the selected game: {error}"))?
        }
    };
    let process_id = child.id();
    drop(child);
    let started_at_unix_ms = now_unix_ms()?;
    log::info!("Started verified library item {item_id} with process {process_id}");
    Ok(LaunchResult {
        item_id: item_id.to_owned(),
        process_id,
        started_at_unix_ms,
    })
}

fn validate_executable(path: &str) -> Result<std::path::PathBuf, String> {
    let executable = Path::new(path)
        .canonicalize()
        .map_err(|error| format!("The verified executable is no longer available: {error}"))?;
    if !executable.is_file() {
        return Err("The verified executable path is not a file.".to_owned());
    }
    #[cfg(windows)]
    if !executable
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
    {
        return Err("Only verified Windows executables can be launched.".to_owned());
    }
    Ok(executable)
}

fn now_unix_ms() -> Result<i64, String> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))?
        .as_millis();
    i64::try_from(millis).map_err(|error| format!("System timestamp is out of range: {error}"))
}

fn required_launch_target(target: Option<&LaunchTarget>) -> Result<&LaunchTarget, String> {
    target.ok_or_else(|| "No verified executable is available for this item.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::validate_executable;

    #[test]
    fn launch_validation_rejects_missing_paths() {
        assert!(
            validate_executable("C:\\ELQYRO test path that does not exist\\missing.exe").is_err()
        );
    }
}

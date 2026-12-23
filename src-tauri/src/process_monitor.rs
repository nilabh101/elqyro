use crate::models::{
    BackgroundProcess, LibraryItem, LibraryKind, ProcessSnapshot, RunningGameProcess,
    UnidentifiedProcess,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessesToUpdate, System};

static PROCESS_SYSTEM: OnceLock<Mutex<System>> = OnceLock::new();
static PROCESS_USAGE_READY: OnceLock<Mutex<bool>> = OnceLock::new();

#[derive(Debug, Clone)]
struct ProcessRecord {
    name: String,
    process_id: u32,
    started_at_unix_ms: Option<i64>,
    executable_path: Option<String>,
    cpu_usage_percent: Option<f32>,
    memory_bytes: u64,
}

pub fn snapshot(
    games: &[LibraryItem],
    applications: &[LibraryItem],
) -> Result<ProcessSnapshot, String> {
    let system = PROCESS_SYSTEM.get_or_init(|| Mutex::new(System::new()));
    let mut system = system
        .lock()
        .map_err(|error| format!("Process monitor lock was poisoned: {error}"))?;
    system.refresh_processes(ProcessesToUpdate::All, true);
    let usage_ready = PROCESS_USAGE_READY.get_or_init(|| Mutex::new(false));
    let mut usage_ready = usage_ready
        .lock()
        .map_err(|error| format!("Process usage baseline lock was poisoned: {error}"))?;

    let records = system
        .processes()
        .iter()
        .map(|(pid, process)| {
            let started_at_unix_ms = process
                .start_time()
                .checked_mul(1000)
                .and_then(|time| i64::try_from(time).ok());
            let cpu_usage = process.cpu_usage();
            ProcessRecord {
                name: process.name().to_string_lossy().trim().to_owned(),
                process_id: pid.as_u32(),
                started_at_unix_ms,
                executable_path: process
                    .exe()
                    .map(|path| path.to_string_lossy().into_owned()),
                cpu_usage_percent: (*usage_ready && cpu_usage.is_finite())
                    .then_some(cpu_usage.max(0.0)),
                memory_bytes: process.memory(),
            }
        })
        .collect();
    *usage_ready = true;
    identify_processes(records, games, applications)
}

fn identify_processes(
    records: Vec<ProcessRecord>,
    games: &[LibraryItem],
    applications: &[LibraryItem],
) -> Result<ProcessSnapshot, String> {
    let mut unique_records = HashMap::new();
    for process in records {
        unique_records.entry(process.process_id).or_insert(process);
    }

    let mut running_games = Vec::new();
    let mut background_applications = Vec::new();
    let mut unidentified_processes = Vec::new();
    let mut unmatched_process_count = 0;

    for process in unique_records.into_values() {
        let game_match = process.executable_path.as_deref().and_then(|path| {
            games
                .iter()
                .filter(|item| item.kind == LibraryKind::Game)
                .filter_map(|item| match_game_path(path, item))
                .max_by_key(|(_, matched_by, path_length)| {
                    (*matched_by == "executablePath", *path_length)
                })
                .map(|(item, matched_by, _)| (item, matched_by))
        });

        if let Some((game, matched_by)) = game_match {
            running_games.push(RunningGameProcess {
                game_id: game.id.clone(),
                game_name: game.name.clone(),
                process_id: process.process_id,
                process_started_at_unix_ms: process.started_at_unix_ms,
                executable_path: process.executable_path,
                matched_by: matched_by.to_owned(),
                cpu_usage_percent: process.cpu_usage_percent,
                memory_bytes: process.memory_bytes,
            });
            continue;
        }

        if process.executable_path.is_none() {
            unidentified_processes.push(UnidentifiedProcess {
                process_id: process.process_id,
                process_started_at_unix_ms: process.started_at_unix_ms,
            });
            continue;
        }
        let known_application = applications.iter().any(|item| {
            item.kind == LibraryKind::Application
                && item.executable_path.as_deref().is_some_and(|path| {
                    paths_equal(path, process.executable_path.as_deref().unwrap_or_default())
                })
        });
        if !known_application {
            unmatched_process_count += 1;
        }
        background_applications.push(BackgroundProcess {
            name: if process.name.is_empty() {
                process
                    .executable_path
                    .as_deref()
                    .and_then(|path| Path::new(path).file_name())
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Unknown application".to_owned())
            } else {
                process.name
            },
            process_id: process.process_id,
            executable_path: process.executable_path,
            cpu_usage_percent: process.cpu_usage_percent,
            memory_bytes: process.memory_bytes,
            known_application,
        });
    }

    running_games.sort_by(|left, right| {
        left.game_name
            .cmp(&right.game_name)
            .then(left.process_id.cmp(&right.process_id))
    });
    background_applications.sort_by(|left, right| {
        right
            .cpu_usage_percent
            .unwrap_or_default()
            .total_cmp(&left.cpu_usage_percent.unwrap_or_default())
    });
    background_applications.truncate(8);

    let refreshed_at_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))?
        .as_millis();
    let refreshed_at_unix_ms = i64::try_from(refreshed_at_unix_ms)
        .map_err(|error| format!("Process scan timestamp is out of range: {error}"))?;

    Ok(ProcessSnapshot {
        running_games,
        background_applications,
        unmatched_process_count,
        path_unavailable_process_count: unidentified_processes.len(),
        unidentified_processes,
        refreshed_at_unix_ms,
    })
}

fn match_game_path<'a>(
    process_path: &str,
    game: &'a LibraryItem,
) -> Option<(&'a LibraryItem, &'static str, usize)> {
    let executable = game.executable_path.as_deref();
    if executable.is_some_and(|path| paths_equal(path, process_path)) {
        return Some((game, "executablePath", process_path.len()));
    }
    if is_launcher(process_path) {
        return None;
    }
    let install_path = game.install_path.as_deref()?;
    let normalized_root = normalize_path(install_path);
    let normalized_executable = normalize_path(process_path);
    let root = normalized_root.trim_end_matches('/');
    (normalized_executable.starts_with(&format!("{root}/"))).then_some((
        game,
        "installDirectory",
        root.len(),
    ))
}

fn paths_equal(left: &str, right: &str) -> bool {
    normalize_path(left) == normalize_path(right)
}

fn normalize_path(path: &str) -> String {
    let normalized = path.replace('\\', "/").trim_end_matches('/').to_owned();
    #[cfg(windows)]
    {
        normalized.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        normalized
    }
}

fn is_launcher(path: &str) -> bool {
    Path::new(path).file_name().is_some_and(|name| {
        [
            "steam.exe",
            "epicgameslauncher.exe",
            "riotclientservices.exe",
            "riotclientux.exe",
            "xboxapp.exe",
        ]
        .iter()
        .any(|launcher| name.to_string_lossy().eq_ignore_ascii_case(launcher))
    })
}

#[cfg(test)]
mod tests {
    use super::{ProcessRecord, identify_processes};
    use crate::models::{ApplicationCategory, InstallationStatus, LibraryItem, LibraryKind};

    fn library_item(
        id: &str,
        kind: LibraryKind,
        executable: &str,
        install_path: &str,
    ) -> LibraryItem {
        LibraryItem {
            id: id.to_owned(),
            kind,
            name: id.to_owned(),
            category: ApplicationCategory::General,
            source: "test".to_owned(),
            source_key: id.to_owned(),
            install_path: Some(install_path.to_owned()),
            executable_path: Some(executable.to_owned()),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            favorite: false,
            launchable: true,
            playtime_minutes: None,
            last_played_at_unix_ms: None,
            launch_target: None,
        }
    }

    fn process(pid: u32, path: &str, cpu: f32) -> ProcessRecord {
        ProcessRecord {
            name: Path::new(path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            process_id: pid,
            started_at_unix_ms: Some(1_000),
            executable_path: Some(path.to_owned()),
            cpu_usage_percent: Some(cpu),
            memory_bytes: 4096,
        }
    }

    use std::path::Path;

    #[test]
    fn identifies_known_game_instances_and_keeps_launcher_unmatched() {
        let games = [library_item(
            "game",
            LibraryKind::Game,
            "C:\\Games\\Example\\game.exe",
            "C:\\Games\\Example",
        )];
        let result = identify_processes(
            vec![
                process(10, "C:\\Games\\Example\\game.exe", 20.0),
                process(11, "C:\\Games\\Example\\game.exe", 10.0),
                process(12, "C:\\Program Files\\Steam\\steam.exe", 0.0),
            ],
            &games,
            &[],
        )
        .expect("process snapshot builds");
        assert_eq!(result.running_games.len(), 2);
        assert_eq!(result.running_games[0].game_id, "game");
        assert_eq!(result.unmatched_process_count, 1);
        assert!(!result.background_applications[0].known_application);
    }

    #[test]
    fn matches_install_directory_but_not_launcher_paths() {
        let games = [library_item(
            "game",
            LibraryKind::Game,
            "C:\\Games\\Example\\game.exe",
            "C:\\Games\\Example",
        )];
        let result = identify_processes(
            vec![
                process(1, "C:\\Games\\Example\\helper.exe", 2.0),
                process(2, "C:\\Games\\Example\\steam.exe", 2.0),
            ],
            &games,
            &[],
        )
        .expect("process snapshot builds");
        assert_eq!(result.running_games.len(), 1);
        assert_eq!(result.running_games[0].matched_by, "installDirectory");
        assert_eq!(result.unmatched_process_count, 1);
    }

    #[test]
    fn known_installed_applications_are_not_labeled_unknown() {
        let app = library_item(
            "editor",
            LibraryKind::Application,
            "C:\\Apps\\editor.exe",
            "C:\\Apps",
        );
        let result = identify_processes(vec![process(1, "C:\\Apps\\editor.exe", 0.0)], &[], &[app])
            .expect("process snapshot builds");
        assert_eq!(result.unmatched_process_count, 0);
        assert!(result.background_applications[0].known_application);
    }
}

#[cfg(target_os = "macos")]
mod macos;
mod steam;
#[cfg(windows)]
mod windows;

use crate::models::{
    ApplicationCategory, InstallationStatus, LaunchTarget, LibraryItem, LibraryKind,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn applications() -> Result<(Vec<LibraryItem>, Vec<String>), String> {
    #[cfg(windows)]
    let (items, warnings) = windows::applications()?;
    #[cfg(target_os = "macos")]
    let (items, warnings) = macos::applications()?;
    #[cfg(not(any(windows, target_os = "macos")))]
    let (items, warnings) = (
        Vec::new(),
        vec!["Installed application discovery is supported on Windows and macOS.".to_owned()],
    );
    Ok((deduplicate(items), warnings))
}

pub fn games(custom_directories: &[String]) -> Result<(Vec<LibraryItem>, Vec<String>), String> {
    #[cfg(windows)]
    let (mut items, mut warnings) = windows::games()?;
    #[cfg(target_os = "macos")]
    let (mut items, mut warnings) = macos::games()?;
    #[cfg(not(any(windows, target_os = "macos")))]
    let (mut items, mut warnings) = (
        Vec::new(),
        vec!["Supported game discovery is available on Windows and macOS.".to_owned()],
    );

    for directory in custom_directories {
        match scan_custom_game_directory(directory) {
            Ok(found) => items.extend(found),
            Err(error) => warnings.push(error),
        }
    }

    Ok((deduplicate(items), warnings))
}

pub fn custom_application(path: &str) -> Result<LibraryItem, String> {
    let (name, executable, install_path) = resolve_custom_application(path)?;
    let executable = path_to_string(&executable);
    let source_key = executable.to_lowercase();
    Ok(make_item(NewLibraryItem {
        kind: LibraryKind::Application,
        name: name.clone(),
        category: classify_application(&name),
        source: "User selected".to_owned(),
        source_key,
        install_path: install_path.or_else(|| Some(parent_path(&executable))),
        executable_path: Some(executable.clone()),
        installation_status: InstallationStatus::Verified,
        is_custom: true,
        launch_target: Some(LaunchTarget::Executable { path: executable }),
    }))
}

fn resolve_custom_application(path: &str) -> Result<(String, PathBuf, Option<String>), String> {
    #[cfg(target_os = "macos")]
    {
        let selected = Path::new(path)
            .canonicalize()
            .map_err(|error| format!("The selected application could not be verified: {error}"))?;
        if selected.is_dir() && is_app_bundle(&selected) {
            let (name, executable) = macos::bundle_identity(&selected);
            let executable = executable.ok_or_else(|| {
                "The selected application bundle does not contain a verified executable.".to_owned()
            })?;
            return Ok((name, executable, Some(path_to_string(&selected))));
        }
    }

    let executable = canonical_file(path)?;
    if !is_supported_executable(&executable) {
        return Err("Choose an application executable supported by this platform.".to_owned());
    }
    let name = executable
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "The selected executable has no usable application name.".to_owned())?
        .to_owned();
    Ok((name, executable, None))
}

pub fn canonical_directory(path: &str) -> Result<PathBuf, String> {
    let canonical = Path::new(path)
        .canonicalize()
        .map_err(|error| format!("The selected directory could not be opened: {error}"))?;
    if !canonical.is_dir() {
        return Err("The selected game location is not a directory.".to_owned());
    }
    Ok(canonical)
}

pub fn scan_custom_game_directory(path: &str) -> Result<Vec<LibraryItem>, String> {
    let root = canonical_directory(path)?;
    let mut files = Vec::new();
    collect_executables(&root, 0, &mut files)?;
    files.sort();
    files.dedup();
    Ok(files
        .into_iter()
        .map(|executable| {
            let name = executable
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("Unknown application")
                .to_owned();
            let executable_path = path_to_string(&executable);
            let source_key = executable_path.to_lowercase();
            make_item(NewLibraryItem {
                kind: LibraryKind::Game,
                name,
                category: ApplicationCategory::Game,
                source: "Custom directory".to_owned(),
                source_key,
                install_path: executable.parent().map(path_to_string),
                executable_path: Some(executable_path.clone()),
                installation_status: InstallationStatus::Verified,
                is_custom: true,
                launch_target: Some(LaunchTarget::Executable {
                    path: executable_path,
                }),
            })
        })
        .collect())
}

fn collect_executables(
    directory: &Path,
    depth: usize,
    results: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > 3 || results.len() >= 500 {
        return Ok(());
    }
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("Could not scan the selected game directory: {error}"))?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!("Could not read an entry in the selected directory: {error}")
        })?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Could not inspect a selected directory entry: {error}"))?;
        let path = entry.path();
        if file_type.is_file() && is_supported_executable(&path) {
            results.push(path.canonicalize().map_err(|error| {
                format!("Could not verify an executable in the selected directory: {error}")
            })?);
        } else if file_type.is_dir() && is_app_bundle(&path) {
            if let Some(executable) = app_bundle_executable(&path) {
                results.push(executable);
            }
        } else if file_type.is_dir() {
            collect_executables(&path, depth + 1, results)?;
        }
        if results.len() >= 500 {
            break;
        }
    }
    Ok(())
}

pub(super) struct NewLibraryItem {
    kind: LibraryKind,
    name: String,
    category: ApplicationCategory,
    source: String,
    source_key: String,
    install_path: Option<String>,
    executable_path: Option<String>,
    installation_status: InstallationStatus,
    is_custom: bool,
    launch_target: Option<LaunchTarget>,
}

pub(super) fn make_item(item: NewLibraryItem) -> LibraryItem {
    let id = stable_id(item.kind, &item.source_key);
    LibraryItem {
        id,
        kind: item.kind,
        name: item.name,
        category: item.category,
        source: item.source,
        source_key: item.source_key,
        install_path: item.install_path,
        executable_path: item.executable_path,
        installation_status: item.installation_status,
        is_custom: item.is_custom,
        favorite: false,
        launchable: item.launch_target.is_some(),
        playtime_minutes: None,
        last_played_at_unix_ms: None,
        launch_target: item.launch_target,
    }
}

pub fn stable_id(kind: LibraryKind, key: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in key.to_lowercase().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{}-{hash:016x}", kind.as_db_value())
}

pub fn classify_application(name: &str) -> ApplicationCategory {
    let normalized = name.to_ascii_lowercase();
    if ["steam", "epic games launcher", "riot client", "xbox"]
        .iter()
        .any(|value| normalized.contains(value))
    {
        ApplicationCategory::Launcher
    } else if [
        "obs studio",
        "blender",
        "davinci resolve",
        "adobe",
        "audacity",
        "premiere",
    ]
    .iter()
    .any(|value| normalized.contains(value))
    {
        ApplicationCategory::Creator
    } else {
        ApplicationCategory::General
    }
}

fn deduplicate(items: Vec<LibraryItem>) -> Vec<LibraryItem> {
    let mut keys = HashSet::new();
    let mut unique = Vec::new();
    for item in items {
        let key = item
            .executable_path
            .as_deref()
            .or(item.install_path.as_deref())
            .unwrap_or(&item.name)
            .replace('\\', "/")
            .to_lowercase();
        if keys.insert((item.kind, key)) {
            unique.push(item);
        }
    }
    unique.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.source.cmp(&right.source))
    });
    unique
}

fn canonical_file(path: &str) -> Result<PathBuf, String> {
    let canonical = Path::new(path)
        .canonicalize()
        .map_err(|error| format!("The selected executable could not be verified: {error}"))?;
    if !canonical.is_file() {
        return Err("The selected application path is not a file.".to_owned());
    }
    Ok(canonical)
}

fn is_supported_executable(path: &Path) -> bool {
    #[cfg(windows)]
    {
        path.extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
    }
    #[cfg(target_os = "macos")]
    {
        path.is_file()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        path.is_file()
    }
}

fn is_app_bundle(path: &Path) -> bool {
    cfg!(target_os = "macos")
        && path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("app"))
}

#[cfg(target_os = "macos")]
fn app_bundle_executable(bundle: &Path) -> Option<PathBuf> {
    macos::bundle_executable(bundle)
}

#[cfg(not(target_os = "macos"))]
fn app_bundle_executable(_bundle: &Path) -> Option<PathBuf> {
    None
}

pub fn path_to_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn parent_path(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(path_to_string)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{NewLibraryItem, classify_application, deduplicate, make_item, stable_id};
    use crate::models::{ApplicationCategory, InstallationStatus, LaunchTarget, LibraryKind};

    #[test]
    fn stable_ids_ignore_path_case() {
        assert_eq!(
            stable_id(LibraryKind::Application, "C:\\Apps\\Tool.exe"),
            stable_id(LibraryKind::Application, "c:\\apps\\tool.EXE")
        );
    }

    #[test]
    fn application_categories_only_classify_recognized_integrations() {
        assert_eq!(
            classify_application("OBS Studio"),
            ApplicationCategory::Creator
        );
        assert_eq!(classify_application("Steam"), ApplicationCategory::Launcher);
        assert_eq!(
            classify_application("Unrecognized Utility"),
            ApplicationCategory::General
        );
    }

    #[test]
    fn duplicate_paths_are_collapsed_without_losing_launchability() {
        let first = make_item(NewLibraryItem {
            kind: LibraryKind::Application,
            name: "Editor".to_owned(),
            category: ApplicationCategory::General,
            source: "Registry".to_owned(),
            source_key: "one".to_owned(),
            install_path: None,
            executable_path: Some("C:\\Apps\\Editor.exe".to_owned()),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            launch_target: Some(LaunchTarget::Executable {
                path: "C:\\Apps\\Editor.exe".to_owned(),
            }),
        });
        let duplicate = make_item(NewLibraryItem {
            kind: LibraryKind::Application,
            name: "Editor".to_owned(),
            category: ApplicationCategory::General,
            source: "Start Menu".to_owned(),
            source_key: "two".to_owned(),
            install_path: None,
            executable_path: Some("c:\\apps\\editor.exe".to_owned()),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            launch_target: None,
        });
        let values = deduplicate(vec![first, duplicate]);
        assert_eq!(values.len(), 1);
        assert!(values[0].launchable);
    }
}

use super::{NewLibraryItem, classify_application, make_item, path_to_string};
use crate::models::{
    ApplicationCategory, InstallationStatus, LaunchTarget, LibraryItem, LibraryKind,
};
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};

pub fn applications() -> Result<(Vec<LibraryItem>, Vec<String>), String> {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    for (hive, hive_name) in [
        (HKEY_CURRENT_USER, "current-user"),
        (HKEY_LOCAL_MACHINE, "local-machine"),
    ] {
        for (view, view_name) in [(0, "64-bit"), (KEY_WOW64_32KEY, "32-bit")] {
            let flags = KEY_READ | view;
            let root = RegKey::predef(hive);
            let uninstall_path = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
            let uninstall = match root.open_subkey_with_flags(uninstall_path, flags) {
                Ok(key) => key,
                Err(_) => continue,
            };
            let entries = match uninstall.enum_keys().collect::<Result<Vec<_>, _>>() {
                Ok(entries) => entries,
                Err(_) => {
                    warnings.push(format!(
                        "Could not enumerate {hive_name} {view_name} installed-application records."
                    ));
                    continue;
                }
            };
            for entry_name in entries {
                let entry = match uninstall.open_subkey_with_flags(&entry_name, flags) {
                    Ok(entry) => entry,
                    Err(_) => continue,
                };
                let display_name: String = match entry.get_value::<String, _>("DisplayName") {
                    Ok(name) if !name.trim().is_empty() => name,
                    _ => continue,
                };
                let system_component: u32 = entry.get_value("SystemComponent").unwrap_or(0);
                if system_component != 0 {
                    continue;
                }
                let install_path: Option<String> = entry.get_value("InstallLocation").ok();
                let install_path = install_path
                    .as_deref()
                    .filter(|value| !value.trim().is_empty())
                    .and_then(canonical_directory);
                let display_icon: Option<String> = entry.get_value("DisplayIcon").ok();
                let executable_path = display_icon
                    .as_deref()
                    .and_then(parse_display_icon_path)
                    .and_then(canonical_executable);
                let launch_target = executable_path
                    .as_ref()
                    .map(|path| LaunchTarget::Executable {
                        path: path_to_string(path),
                    });
                let status = if install_path.is_some() || executable_path.is_some() {
                    InstallationStatus::Verified
                } else {
                    InstallationStatus::MetadataOnly
                };
                let source_key = format!("{hive_name}:{view_name}:{entry_name}");
                items.push(make_item(NewLibraryItem {
                    kind: LibraryKind::Application,
                    name: display_name.clone(),
                    category: classify_application(&display_name),
                    source: "Windows installed-app registry".to_owned(),
                    source_key,
                    install_path,
                    executable_path: executable_path.as_deref().map(path_to_string),
                    installation_status: status,
                    is_custom: false,
                    launch_target,
                }));
            }
        }
    }

    discover_start_menu_shortcuts(&mut items, &mut warnings);
    Ok((items, warnings))
}

fn discover_start_menu_shortcuts(items: &mut Vec<LibraryItem>, warnings: &mut Vec<String>) {
    let roots = [
        std::env::var_os("APPDATA").map(PathBuf::from).map(|path| {
            path.join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
        }),
        std::env::var_os("PROGRAMDATA")
            .map(PathBuf::from)
            .map(|path| {
                path.join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
            }),
    ];
    for root in roots.into_iter().flatten().filter(|path| path.is_dir()) {
        let mut shortcuts = Vec::new();
        if let Err(error) = collect_shortcuts(&root, 0, &mut shortcuts) {
            warnings.push(format!(
                "Some Start Menu shortcuts could not be inspected: {error}"
            ));
        }
        for shortcut in shortcuts {
            let Some(name) = shortcut.file_stem().and_then(|value| value.to_str()) else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let shortcut_path = path_to_string(&shortcut);
            items.push(make_item(NewLibraryItem {
                kind: LibraryKind::Application,
                name: name.to_owned(),
                category: classify_application(name),
                source: "Start Menu shortcut".to_owned(),
                source_key: shortcut_path,
                install_path: None,
                executable_path: None,
                installation_status: InstallationStatus::ShortcutOnly,
                is_custom: false,
                launch_target: None,
            }));
        }
    }
}

fn collect_shortcuts(
    directory: &Path,
    depth: usize,
    output: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > 5 || output.len() >= 1000 {
        return Ok(());
    }
    let entries = std::fs::read_dir(directory).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        let path = entry.path();
        if file_type.is_file()
            && path
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case("lnk"))
        {
            output.push(path);
        } else if file_type.is_dir() {
            collect_shortcuts(&path, depth + 1, output)?;
        }
        if output.len() >= 1000 {
            break;
        }
    }
    Ok(())
}

fn parse_display_icon_path(raw: &str) -> Option<PathBuf> {
    let value = raw.trim();
    let path = if let Some(after_quote) = value.strip_prefix('"') {
        let (path, _) = after_quote.split_once('"')?;
        path
    } else {
        value
            .rsplit_once(',')
            .filter(|(_, suffix)| suffix.trim().parse::<i32>().is_ok())
            .map_or(value, |(path, _)| path)
    };
    (!path.trim().is_empty()).then(|| PathBuf::from(path.trim()))
}

fn canonical_executable(path: PathBuf) -> Option<PathBuf> {
    let path = path.canonicalize().ok()?;
    (path.is_file()
        && path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("exe")))
    .then_some(path)
}

fn canonical_directory(path: &str) -> Option<String> {
    let path = Path::new(path).canonicalize().ok()?;
    path.is_dir().then(|| path_to_string(&path))
}

pub fn games() -> Result<(Vec<LibraryItem>, Vec<String>), String> {
    let roots = steam_roots()
        .into_iter()
        .map(|root| {
            let executable = root.join("steam.exe");
            (root, executable.is_file().then_some(executable))
        })
        .collect::<Vec<_>>();
    let (mut items, mut warnings) = super::steam::games(&roots);
    discover_epic_games(&mut items, &mut warnings);
    discover_riot_games(&mut items, &mut warnings);
    warnings.push(
        "Xbox and Microsoft Store package discovery is unavailable; protected package locations are not scanned.".to_owned(),
    );
    Ok((items, warnings))
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(key) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Software\Valve\Steam", KEY_READ)
    {
        for value_name in ["SteamPath", "InstallPath"] {
            if let Ok(path) = key.get_value::<String, _>(value_name) {
                roots.push(PathBuf::from(path));
            }
        }
    }
    for variable in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(path) = std::env::var_os(variable) {
            roots.push(PathBuf::from(path).join("Steam"));
        }
    }
    unique_directories(roots)
}

fn unique_directories(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    paths
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .filter(|path| path.is_dir())
        .filter(|path| seen.insert(path.to_string_lossy().to_lowercase()))
        .collect()
}

fn discover_epic_games(items: &mut Vec<LibraryItem>, warnings: &mut Vec<String>) {
    let Some(program_data) = std::env::var_os("PROGRAMDATA") else {
        return;
    };
    let manifests = PathBuf::from(program_data)
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let entries = match std::fs::read_dir(manifests) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("item"))
        {
            continue;
        }
        let manifest = match std::fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(_) => {
                warnings.push("An Epic Games manifest could not be read.".to_owned());
                continue;
            }
        };
        let value: serde_json::Value = match serde_json::from_str(&manifest) {
            Ok(value) => value,
            Err(_) => {
                warnings.push("An Epic Games manifest had invalid JSON.".to_owned());
                continue;
            }
        };
        if value
            .get("bIsApplication")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let Some(name) = value
            .get("DisplayName")
            .or_else(|| value.get("AppName"))
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
        else {
            continue;
        };
        let Some(install_location) = value
            .get("InstallLocation")
            .and_then(serde_json::Value::as_str)
        else {
            continue;
        };
        let Ok(install_path) = Path::new(install_location).canonicalize() else {
            continue;
        };
        if !install_path.is_dir() {
            continue;
        }
        let executable_path = value
            .get("LaunchExecutable")
            .and_then(serde_json::Value::as_str)
            .filter(|path| !path.trim().is_empty())
            .and_then(|relative| canonical_child_file(&install_path, relative));
        let launch_target = executable_path
            .as_ref()
            .map(|path| LaunchTarget::Executable {
                path: path_to_string(path),
            });
        let source_key = value
            .get("CatalogItemId")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| path_to_string(&install_path).to_lowercase());
        items.push(make_item(NewLibraryItem {
            kind: LibraryKind::Game,
            name: name.to_owned(),
            category: ApplicationCategory::Game,
            source: "Epic Games".to_owned(),
            source_key,
            install_path: Some(path_to_string(&install_path)),
            executable_path: executable_path.as_deref().map(path_to_string),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            launch_target,
        }));
    }
}

fn canonical_child_file(root: &Path, relative: &str) -> Option<PathBuf> {
    let candidate = Path::new(relative);
    if candidate.is_absolute() {
        return None;
    }
    let candidate = root.join(candidate).canonicalize().ok()?;
    if !candidate.starts_with(root) || !candidate.is_file() {
        return None;
    }
    candidate
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
        .then_some(candidate)
}

fn discover_riot_games(items: &mut Vec<LibraryItem>, warnings: &mut Vec<String>) {
    let Some(program_data) = std::env::var_os("PROGRAMDATA") else {
        return;
    };
    let metadata = PathBuf::from(program_data)
        .join("Riot Games")
        .join("RiotClientInstalls.json");
    let contents = match std::fs::read_to_string(metadata) {
        Ok(contents) => contents,
        Err(_) => return,
    };
    let value: serde_json::Value = match serde_json::from_str(&contents) {
        Ok(value) => value,
        Err(_) => {
            warnings.push("Riot Client installation metadata had invalid JSON.".to_owned());
            return;
        }
    };
    let Some(products) = value
        .get("product_install")
        .and_then(serde_json::Value::as_array)
    else {
        warnings.push(
            "Riot Client metadata does not expose a supported product-install list.".to_owned(),
        );
        return;
    };
    for product in products {
        let Some(product_id) = product
            .get("product")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
        else {
            continue;
        };
        let Some(path) = product.get("path").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Ok(install_path) = Path::new(path).canonicalize() else {
            continue;
        };
        if !install_path.is_dir() {
            continue;
        }
        let (name, candidates): (&str, &[&str]) = match product_id.to_ascii_lowercase().as_str() {
            "valorant" => ("VALORANT", &["live\\VALORANT.exe"]),
            "league_of_legends" | "leagueoflegends" => {
                ("League of Legends", &["League of Legends.exe"])
            }
            _ => (product_id, &[]),
        };
        let executable_path = candidates
            .iter()
            .find_map(|candidate| canonical_child_file(&install_path, candidate));
        let launch_target = executable_path
            .as_ref()
            .map(|path| LaunchTarget::Executable {
                path: path_to_string(path),
            });
        items.push(make_item(NewLibraryItem {
            kind: LibraryKind::Game,
            name: name.to_owned(),
            category: ApplicationCategory::Game,
            source: "Riot Client".to_owned(),
            source_key: format!("riot:{product_id}"),
            install_path: Some(path_to_string(&install_path)),
            executable_path: executable_path.as_deref().map(path_to_string),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            launch_target,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::parse_display_icon_path;
    use std::path::PathBuf;

    #[test]
    fn display_icon_parser_does_not_keep_icon_index_as_part_of_path() {
        assert_eq!(
            parse_display_icon_path("\"C:\\\\Apps\\\\editor.exe\",0"),
            Some(PathBuf::from("C:\\\\Apps\\\\editor.exe"))
        );
        assert_eq!(
            parse_display_icon_path("C:\\\\Apps\\\\editor.exe"),
            Some(PathBuf::from("C:\\\\Apps\\\\editor.exe"))
        );
    }
}

use super::{NewLibraryItem, classify_application, make_item, path_to_string};
use crate::models::{
    ApplicationCategory, InstallationStatus, LaunchTarget, LibraryItem, LibraryKind,
};
use plist::Value;
use std::path::{Path, PathBuf};

pub fn applications() -> Result<(Vec<LibraryItem>, Vec<String>), String> {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    for root in application_roots() {
        if !root.is_dir() {
            continue;
        }
        if let Err(error) = discover_bundles(&root, 0, &mut items) {
            warnings.push(format!(
                "Some application bundles could not be inspected: {error}"
            ));
        }
    }
    Ok((items, warnings))
}

pub fn games() -> Result<(Vec<LibraryItem>, Vec<String>), String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut roots = Vec::new();
    if let Some(home) = home.as_ref() {
        roots.push(
            home.join("Library")
                .join("Application Support")
                .join("Steam"),
        );
    }
    roots.push(PathBuf::from("/Users/Shared/Steam"));
    let clients = steam_clients();
    let roots = roots
        .into_iter()
        .filter_map(|root| root.canonicalize().ok())
        .filter(|root| root.is_dir())
        .map(|root| {
            let client = clients.iter().find(|client| client.is_file()).cloned();
            (root, client)
        })
        .collect::<Vec<_>>();
    let (items, mut warnings) = super::steam::games(&roots);
    warnings
        .push("Epic Games and Riot Client game discovery is not implemented for macOS.".to_owned());
    Ok((items, warnings))
}

pub(super) fn bundle_executable(bundle: &Path) -> Option<PathBuf> {
    let canonical_bundle = bundle.canonicalize().ok()?;
    if !canonical_bundle.is_dir()
        || !canonical_bundle
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("app"))
    {
        return None;
    }
    executable_from_info_plist(&canonical_bundle)
}

fn application_roots() -> Vec<PathBuf> {
    let mut roots = vec![PathBuf::from("/Applications")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    roots
}

fn steam_clients() -> Vec<PathBuf> {
    let mut bundles = vec![PathBuf::from("/Applications/Steam.app")];
    if let Some(home) = std::env::var_os("HOME") {
        bundles.push(PathBuf::from(home).join("Applications").join("Steam.app"));
    }
    bundles
        .into_iter()
        .filter_map(|bundle| executable_from_info_plist(&bundle))
        .collect()
}

fn discover_bundles(
    directory: &Path,
    depth: usize,
    items: &mut Vec<LibraryItem>,
) -> Result<(), String> {
    if depth > 3 || items.len() >= 1000 {
        return Ok(());
    }
    let entries = std::fs::read_dir(directory).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if !file_type.is_dir() {
            continue;
        }
        let bundle = entry.path();
        if bundle
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("app"))
        {
            let canonical_bundle = bundle.canonicalize().map_err(|error| error.to_string())?;
            let (name, executable) = bundle_identity(&canonical_bundle);
            let source_key = path_to_string(&canonical_bundle).to_lowercase();
            let launch_target = executable.as_ref().map(|path| LaunchTarget::Executable {
                path: path_to_string(path),
            });
            items.push(make_item(NewLibraryItem {
                kind: LibraryKind::Application,
                name: name.clone(),
                category: classify_application(&name),
                source: "macOS application bundle".to_owned(),
                source_key,
                install_path: Some(path_to_string(&canonical_bundle)),
                executable_path: executable.as_deref().map(path_to_string),
                installation_status: InstallationStatus::Verified,
                is_custom: false,
                launch_target,
            }));
        } else {
            discover_bundles(&bundle, depth + 1, items)?;
        }
        if items.len() >= 1000 {
            break;
        }
    }
    Ok(())
}

pub(super) fn bundle_identity(bundle: &Path) -> (String, Option<PathBuf>) {
    let fallback_name = bundle
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Unknown application")
        .to_owned();
    let name = Value::from_file(bundle.join("Contents").join("Info.plist"))
        .ok()
        .and_then(|value| {
            value
                .as_dictionary()?
                .get("CFBundleDisplayName")
                .or_else(|| value.as_dictionary()?.get("CFBundleName"))
                .and_then(Value::as_string)
                .map(str::to_owned)
        })
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(fallback_name);
    let executable = executable_from_info_plist(bundle);
    (name, executable)
}

fn executable_from_info_plist(bundle: &Path) -> Option<PathBuf> {
    let canonical_bundle = bundle.canonicalize().ok()?;
    if !canonical_bundle.is_dir() {
        return None;
    }
    let info = Value::from_file(canonical_bundle.join("Contents").join("Info.plist")).ok()?;
    let dictionary = info.as_dictionary()?;
    let executable_name = dictionary.get("CFBundleExecutable")?.as_string()?;
    let executable_root = canonical_bundle.join("Contents").join("MacOS");
    let executable = executable_root.join(executable_name).canonicalize().ok()?;
    if executable.is_file() && executable.starts_with(executable_root.canonicalize().ok()?) {
        Some(executable)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::bundle_executable;
    use std::path::Path;

    #[test]
    fn refuses_non_app_bundle_paths() {
        assert!(bundle_executable(Path::new("/Applications")).is_none());
    }
}

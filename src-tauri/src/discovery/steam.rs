use super::{NewLibraryItem, make_item, path_to_string};
use crate::models::{
    ApplicationCategory, InstallationStatus, LaunchTarget, LibraryItem, LibraryKind,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn games(roots: &[(PathBuf, Option<PathBuf>)]) -> (Vec<LibraryItem>, Vec<String>) {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    for (root, steam_executable) in roots {
        for library in libraries(root, &mut warnings) {
            let steamapps = library.join("steamapps");
            let entries = match std::fs::read_dir(&steamapps) {
                Ok(entries) => entries,
                Err(_) => continue,
            };
            for entry in entries.flatten() {
                let manifest = entry.path();
                if !manifest
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("appmanifest_") && name.ends_with(".acf"))
                {
                    continue;
                }
                let source = match std::fs::read_to_string(&manifest) {
                    Ok(source) => source,
                    Err(_) => {
                        warnings.push("A Steam app manifest could not be read.".to_owned());
                        continue;
                    }
                };
                let app = match parse_vdf(&source)
                    .ok()
                    .and_then(|root| get_object(&root, "AppState").cloned())
                {
                    Some(app) => app,
                    None => {
                        warnings.push("A Steam app manifest had an unsupported format.".to_owned());
                        continue;
                    }
                };
                if get_string(&app, "type").is_some_and(|kind| !kind.eq_ignore_ascii_case("game")) {
                    continue;
                }
                let Some(app_id) = get_string(&app, "appid") else {
                    continue;
                };
                if app_id.parse::<u32>().is_err() {
                    continue;
                }
                let Some(name) = get_string(&app, "name").filter(|name| !name.trim().is_empty())
                else {
                    continue;
                };
                let Some(install_dir) = get_string(&app, "installdir") else {
                    continue;
                };
                let install_path = steamapps.join("common").join(install_dir);
                let Ok(install_path) = install_path.canonicalize() else {
                    continue;
                };
                if !install_path.is_dir() {
                    continue;
                }
                let executable_path = find_top_level_executable(&install_path);
                let launch_target = steam_executable
                    .as_ref()
                    .filter(|executable| executable.is_file())
                    .map(|executable| LaunchTarget::Steam {
                        executable: path_to_string(executable),
                        app_id: app_id.to_owned(),
                    })
                    .or_else(|| {
                        executable_path
                            .as_ref()
                            .map(|path| LaunchTarget::Executable {
                                path: path_to_string(path),
                            })
                    });
                items.push(make_item(NewLibraryItem {
                    kind: LibraryKind::Game,
                    name: name.to_owned(),
                    category: ApplicationCategory::Game,
                    source: "Steam".to_owned(),
                    source_key: format!("steam:{app_id}"),
                    install_path: Some(path_to_string(&install_path)),
                    executable_path: executable_path.as_deref().map(path_to_string),
                    installation_status: InstallationStatus::Verified,
                    is_custom: false,
                    launch_target,
                }));
            }
        }
    }
    (items, warnings)
}

fn libraries(root: &Path, warnings: &mut Vec<String>) -> Vec<PathBuf> {
    let mut roots = vec![root.to_path_buf()];
    let manifest = root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(contents) = std::fs::read_to_string(manifest) {
        match parse_vdf(&contents) {
            Ok(value) => {
                if let Some(folder) = get_object(&value, "libraryfolders") {
                    for child in folder.values() {
                        match child {
                            VdfValue::Text(path) => roots.push(PathBuf::from(path)),
                            VdfValue::Object(entry) => {
                                if let Some(path) = get_string(entry, "path") {
                                    roots.push(PathBuf::from(path));
                                }
                            }
                        }
                    }
                }
            }
            Err(_) => warnings.push("Steam library locations could not be parsed.".to_owned()),
        }
    }
    let mut seen = std::collections::HashSet::new();
    roots
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .filter(|path| path.is_dir())
        .filter(|path| seen.insert(path.to_string_lossy().to_lowercase()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum VdfValue {
    Text(String),
    Object(BTreeMap<String, VdfValue>),
}

#[derive(Debug, PartialEq, Eq)]
enum VdfToken {
    Text(String),
    Open,
    Close,
}

fn parse_vdf(source: &str) -> Result<BTreeMap<String, VdfValue>, String> {
    let tokens = tokenize_vdf(source)?;
    let mut cursor = 0;
    let mut root = BTreeMap::new();
    while cursor < tokens.len() {
        let Some(VdfToken::Text(key)) = tokens.get(cursor) else {
            return Err("Expected a VDF key.".to_owned());
        };
        let key = key.to_ascii_lowercase();
        cursor += 1;
        match tokens.get(cursor) {
            Some(VdfToken::Open) => {
                cursor += 1;
                root.insert(
                    key,
                    VdfValue::Object(parse_vdf_object(&tokens, &mut cursor)?),
                );
            }
            Some(VdfToken::Text(value)) => {
                root.insert(key, VdfValue::Text(value.clone()));
                cursor += 1;
            }
            _ => return Err("Expected a VDF value.".to_owned()),
        }
    }
    Ok(root)
}

fn parse_vdf_object(
    tokens: &[VdfToken],
    cursor: &mut usize,
) -> Result<BTreeMap<String, VdfValue>, String> {
    let mut values = BTreeMap::new();
    loop {
        match tokens.get(*cursor) {
            Some(VdfToken::Close) => {
                *cursor += 1;
                return Ok(values);
            }
            Some(VdfToken::Text(key)) => {
                let key = key.to_ascii_lowercase();
                *cursor += 1;
                match tokens.get(*cursor) {
                    Some(VdfToken::Open) => {
                        *cursor += 1;
                        values.insert(key, VdfValue::Object(parse_vdf_object(tokens, cursor)?));
                    }
                    Some(VdfToken::Text(value)) => {
                        values.insert(key, VdfValue::Text(value.clone()));
                        *cursor += 1;
                    }
                    _ => return Err("Expected a VDF value.".to_owned()),
                }
            }
            None => return Err("A VDF object was not closed.".to_owned()),
            Some(VdfToken::Open) => return Err("Unexpected VDF opening brace.".to_owned()),
        }
    }
}

fn tokenize_vdf(source: &str) -> Result<Vec<VdfToken>, String> {
    let mut chars = source.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(character) = chars.next() {
        match character {
            '{' => tokens.push(VdfToken::Open),
            '}' => tokens.push(VdfToken::Close),
            '"' => {
                let mut value = String::new();
                let mut closed = false;
                while let Some(character) = chars.next() {
                    match character {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => match chars.next() {
                            Some('\\') => value.push('\\'),
                            Some('"') => value.push('"'),
                            Some(other) => {
                                value.push('\\');
                                value.push(other);
                            }
                            None => return Err("A quoted VDF value ended unexpectedly.".to_owned()),
                        },
                        other => value.push(other),
                    }
                }
                if !closed {
                    return Err("A quoted VDF value was not closed.".to_owned());
                }
                tokens.push(VdfToken::Text(value));
            }
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            whitespace if whitespace.is_whitespace() => {}
            other => {
                let mut value = String::from(other);
                while let Some(next) = chars.peek().copied() {
                    if next.is_whitespace() || next == '{' || next == '}' {
                        break;
                    }
                    value.push(next);
                    chars.next();
                }
                tokens.push(VdfToken::Text(value));
            }
        }
    }
    Ok(tokens)
}

fn get_object<'a>(
    values: &'a BTreeMap<String, VdfValue>,
    key: &str,
) -> Option<&'a BTreeMap<String, VdfValue>> {
    match values.get(&key.to_ascii_lowercase())? {
        VdfValue::Object(value) => Some(value),
        VdfValue::Text(_) => None,
    }
}

fn get_string<'a>(values: &'a BTreeMap<String, VdfValue>, key: &str) -> Option<&'a str> {
    match values.get(&key.to_ascii_lowercase())? {
        VdfValue::Text(value) => Some(value),
        VdfValue::Object(_) => None,
    }
}

fn find_top_level_executable(directory: &Path) -> Option<PathBuf> {
    std::fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
        })
        .and_then(|path| path.canonicalize().ok())
}

#[cfg(test)]
mod tests {
    use super::{VdfToken, get_object, get_string, parse_vdf, tokenize_vdf};

    #[test]
    fn parses_nested_steam_library_metadata_and_escaped_paths() {
        let source = r#"
            "libraryfolders"
            {
                "0" { "path" "C:\\Steam" }
                "1" { "path" "D:\\Games" }
            }
        "#;
        let value = parse_vdf(source).expect("VDF parses");
        let folders = get_object(&value, "libraryfolders").expect("folder object");
        let second = get_object(folders, "1").expect("second folder");
        assert_eq!(get_string(second, "path"), Some("D:\\Games"));
    }

    #[test]
    fn rejects_unclosed_vdf_quotes() {
        assert!(tokenize_vdf("\"unterminated").is_err());
        assert_eq!(
            tokenize_vdf("\"AppState\" { }").expect("valid tokens"),
            vec![
                VdfToken::Text("AppState".to_owned()),
                VdfToken::Open,
                VdfToken::Close
            ]
        );
    }
}

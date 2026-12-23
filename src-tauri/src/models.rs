use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LibraryKind {
    Application,
    Game,
}

impl LibraryKind {
    pub fn as_db_value(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Game => "game",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "application" => Some(Self::Application),
            "game" => Some(Self::Game),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApplicationCategory {
    General,
    Game,
    Creator,
    Launcher,
}

impl ApplicationCategory {
    pub fn as_db_value(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Game => "game",
            Self::Creator => "creator",
            Self::Launcher => "launcher",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "general" => Some(Self::General),
            "game" => Some(Self::Game),
            "creator" => Some(Self::Creator),
            "launcher" => Some(Self::Launcher),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallationStatus {
    Verified,
    MetadataOnly,
    ShortcutOnly,
}

impl InstallationStatus {
    pub fn as_db_value(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::MetadataOnly => "metadataOnly",
            Self::ShortcutOnly => "shortcutOnly",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "verified" => Some(Self::Verified),
            "metadataOnly" => Some(Self::MetadataOnly),
            "shortcutOnly" => Some(Self::ShortcutOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LaunchTarget {
    Executable { path: String },
    Steam { executable: String, app_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub kind: LibraryKind,
    pub name: String,
    pub category: ApplicationCategory,
    pub source: String,
    pub source_key: String,
    pub install_path: Option<String>,
    pub executable_path: Option<String>,
    pub installation_status: InstallationStatus,
    pub is_custom: bool,
    pub favorite: bool,
    pub launchable: bool,
    pub playtime_minutes: Option<u64>,
    pub last_played_at_unix_ms: Option<i64>,
    #[serde(skip)]
    pub launch_target: Option<LaunchTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryResponse {
    pub items: Vec<LibraryItem>,
    pub warnings: Vec<String>,
    pub refreshed_at_unix_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartMode {
    pub id: String,
    pub name: String,
    pub item_ids: Vec<String>,
    pub enabled: bool,
    pub updated_at_unix_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserPreferences {
    pub accent: Option<String>,
    pub layout: Option<String>,
    pub sidebar_collapsed: Option<bool>,
    pub game_view: Option<String>,
    pub notifications: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub item_id: String,
    pub process_id: u32,
    pub started_at_unix_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeRunOutcome {
    pub item_id: String,
    pub process_id: Option<u32>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeRunReport {
    pub mode_id: String,
    pub outcomes: Vec<ModeRunOutcome>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterface {
    pub name: String,
    pub received_bytes: u64,
    pub transmitted_bytes: u64,
}

use crate::gpu_info::GpuInformation;
use crate::system_info::SystemSnapshot;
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringConfig {
    pub polling_interval_seconds: u8,
    pub history_sample_interval_seconds: u8,
}

impl Default for MonitoringConfig {
    fn default() -> Self {
        Self {
            polling_interval_seconds: 3,
            history_sample_interval_seconds: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObsConnectionSettings {
    pub host: String,
    pub port: u16,
    pub allow_remote: bool,
    #[serde(default)]
    pub credential_saved: bool,
}

impl Default for ObsConnectionSettings {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 4455,
            allow_remote: false,
            credential_saved: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StreamProfile {
    pub id: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub target_platform: String,
    pub resolution: String,
    pub frame_rate: u16,
    pub encoder: String,
    pub recording_location: String,
    pub recording_format: String,
    pub recording_quality: String,
    pub filename_pattern: String,
    pub updated_at_unix_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningGameProcess {
    pub game_id: String,
    pub game_name: String,
    pub process_id: u32,
    pub process_started_at_unix_ms: Option<i64>,
    pub executable_path: Option<String>,
    pub matched_by: String,
    pub cpu_usage_percent: Option<f32>,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundProcess {
    pub name: String,
    pub process_id: u32,
    pub executable_path: Option<String>,
    pub cpu_usage_percent: Option<f32>,
    pub memory_bytes: u64,
    pub known_application: bool,
}

#[derive(Debug, Clone)]
pub struct UnidentifiedProcess {
    pub process_id: u32,
    pub process_started_at_unix_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSnapshot {
    pub running_games: Vec<RunningGameProcess>,
    pub background_applications: Vec<BackgroundProcess>,
    pub unmatched_process_count: usize,
    pub path_unavailable_process_count: usize,
    #[serde(skip_serializing)]
    pub unidentified_processes: Vec<UnidentifiedProcess>,
    pub refreshed_at_unix_ms: i64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum GameSessionStatus {
    Active,
    ObservedExit,
    TrackingInterrupted,
}

impl GameSessionStatus {
    pub fn as_db_value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::ObservedExit => "observedExit",
            Self::TrackingInterrupted => "trackingInterrupted",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "observedExit" => Some(Self::ObservedExit),
            "trackingInterrupted" => Some(Self::TrackingInterrupted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SessionStartSource {
    ProcessStart,
    FirstObserved,
}

impl SessionStartSource {
    pub fn as_db_value(self) -> &'static str {
        match self {
            Self::ProcessStart => "processStart",
            Self::FirstObserved => "firstObserved",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "processStart" => Some(Self::ProcessStart),
            "firstObserved" => Some(Self::FirstObserved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSession {
    pub id: String,
    pub game_id: String,
    pub game_name: String,
    pub started_at_unix_ms: i64,
    pub ended_at_unix_ms: Option<i64>,
    pub duration_seconds: u64,
    pub status: GameSessionStatus,
    pub start_source: SessionStartSource,
    pub process_ids: Vec<u32>,
    pub executable_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEvent {
    pub event_type: GameSessionStatus,
    pub session_id: String,
    pub game_name: String,
    pub occurred_at_unix_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MostPlayedGame {
    pub game_id: String,
    pub game_name: String,
    pub tracked_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaytimeSummary {
    pub tracked_seconds: u64,
    pub today_seconds: u64,
    pub week_seconds: u64,
    pub most_played_games: Vec<MostPlayedGame>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkThroughput {
    pub download_bytes_per_second: Option<f64>,
    pub upload_bytes_per_second: Option<f64>,
    pub interfaces: Vec<NetworkInterfaceThroughput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterfaceThroughput {
    pub name: String,
    pub download_bytes_per_second: Option<f64>,
    pub upload_bytes_per_second: Option<f64>,
    pub traffic_observed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceSample {
    pub sampled_at_unix_ms: i64,
    pub cpu_usage_percent: Option<f32>,
    pub gpu_usage_percent: Option<f32>,
    pub memory_usage_percent: Option<f64>,
    pub gpu_memory_used_bytes: Option<u64>,
    pub gpu_memory_total_bytes: Option<u64>,
    pub gpu_temperature_celsius: Option<u32>,
    pub download_bytes_per_second: Option<f64>,
    pub upload_bytes_per_second: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceHistory {
    pub samples: Vec<PerformanceSample>,
    pub collection_started_at_unix_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum InsightSeverity {
    Information,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum InsightActionType {
    Informational,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamingInsight {
    pub id: String,
    pub observation: String,
    pub supporting_data: String,
    pub severity: InsightSeverity,
    pub observed_at_unix_ms: i64,
    pub suggested_action: String,
    pub action_type: InsightActionType,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamingDashboard {
    pub system_snapshot: SystemSnapshot,
    pub gpu_information: GpuInformation,
    pub process_snapshot: ProcessSnapshot,
    pub network_throughput: NetworkThroughput,
    pub active_sessions: Vec<GameSession>,
    pub recent_sessions: Vec<GameSession>,
    pub playtime: PlaytimeSummary,
    pub performance_history: PerformanceHistory,
    pub insights: Vec<GamingInsight>,
    pub session_events: Vec<SessionEvent>,
    pub monitoring_config: MonitoringConfig,
}

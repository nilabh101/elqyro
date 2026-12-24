use crate::models::{
    ApplicationCategory, GameSession, GameSessionStatus, InstallationStatus, LibraryItem,
    LibraryKind, MonitoringConfig, MostPlayedGame, ObsConnectionSettings, PerformanceHistory,
    PerformanceSample, PlaytimeSummary, RunningGameProcess, SessionEvent, SessionStartSource,
    SmartMode, StreamProfile, UnidentifiedProcess, UserPreferences,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const INITIAL_MODES: [(&str, &str); 6] = [
    ("gaming", "Gaming"),
    ("streaming", "Streaming"),
    ("movie-night", "Movie Night"),
    ("music", "Music"),
    ("recording", "Recording"),
    ("work-to-play", "Work to Play"),
];

const PERFORMANCE_RETENTION_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const MAX_PERFORMANCE_SAMPLES: i64 = 20_160;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct ProcessIdentity {
    process_id: u32,
    process_started_at_unix_ms: Option<i64>,
    executable_path: Option<String>,
}

#[derive(Debug)]
struct ActiveSessionRow {
    id: String,
    game_id: String,
    game_name: String,
    started_at_unix_ms: i64,
    process_identities: Vec<ProcessIdentity>,
    last_observed_at_unix_ms: Option<i64>,
}

pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        let connection = Connection::open(path)
            .map_err(|error| format!("Could not open the local database: {error}"))?;
        Self::from_connection(connection)
    }

    fn from_connection(connection: Connection) -> Result<Self, String> {
        connection
            .busy_timeout(std::time::Duration::from_secs(3))
            .map_err(|error| format!("Could not configure the local database: {error}"))?;
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|error| format!("Could not enable database constraints: {error}"))?;
        migrate(&connection)?;
        let database = Self {
            connection: Mutex::new(connection),
        };
        database.ensure_default_modes()?;
        Ok(database)
    }

    pub fn replace_discovered_items(
        &self,
        kind: LibraryKind,
        items: &[LibraryItem],
    ) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Could not start a library update: {error}"))?;
        for item in items {
            insert_item(&transaction, item, item.is_custom)?;
        }
        let current_ids = items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<HashSet<_>>();
        let stale_ids = {
            let mut statement = transaction
                .prepare(
                    "SELECT id FROM library_items WHERE kind = ?1 AND (is_custom = 0 OR source = 'Custom directory')",
                )
                .map_err(|error| format!("Could not prepare library cleanup: {error}"))?;
            let rows = statement
                .query_map([kind.as_db_value()], |row| row.get::<_, String>(0))
                .map_err(|error| format!("Could not find stale library records: {error}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|error| format!("Could not read stale library records: {error}"))?
        };
        for id in stale_ids {
            if !current_ids.contains(id.as_str()) {
                transaction
                    .execute("DELETE FROM library_items WHERE id = ?1", [id])
                    .map_err(|error| format!("Could not remove a stale library record: {error}"))?;
            }
        }
        transaction
            .commit()
            .map_err(|error| format!("Could not save discovered library records: {error}"))
    }

    pub fn add_custom_item(&self, item: &LibraryItem) -> Result<(), String> {
        let connection = self.lock()?;
        insert_item(&connection, item, true)
    }

    pub fn list_items(&self, kind: LibraryKind) -> Result<Vec<LibraryItem>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT i.id, i.kind, i.name, i.category, i.source, i.source_key, \
                 i.install_path, i.executable_path, i.launch_target_json, \
                 i.installation_status, i.is_custom, i.favorite, \
                 CASE WHEN COUNT(s.id) = 0 THEN NULL ELSE SUM(s.duration_seconds) / 60 END, \
                 MAX(s.ended_at_unix_ms) \
                 FROM library_items i LEFT JOIN game_sessions s ON s.game_id = i.id \
                 WHERE i.kind = ?1 GROUP BY i.id ORDER BY lower(i.name)",
            )
            .map_err(|error| format!("Could not read the library: {error}"))?;
        let rows = statement
            .query_map([kind.as_db_value()], read_item)
            .map_err(|error| format!("Could not read library records: {error}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Could not decode a library record: {error}"))
    }

    pub fn get_item(&self, id: &str) -> Result<Option<LibraryItem>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT i.id, i.kind, i.name, i.category, i.source, i.source_key, \
                 i.install_path, i.executable_path, i.launch_target_json, \
                 i.installation_status, i.is_custom, i.favorite, \
                 CASE WHEN COUNT(s.id) = 0 THEN NULL ELSE SUM(s.duration_seconds) / 60 END, \
                 MAX(s.ended_at_unix_ms) \
                 FROM library_items i LEFT JOIN game_sessions s ON s.game_id = i.id \
                 WHERE i.id = ?1 GROUP BY i.id",
            )
            .map_err(|error| format!("Could not prepare a library lookup: {error}"))?;
        statement
            .query_row([id], read_item)
            .optional()
            .map_err(|error| format!("Could not look up the library item: {error}"))
    }

    pub fn set_favorite(&self, id: &str, favorite: bool) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE library_items SET favorite = ?1 WHERE id = ?2",
                params![favorite, id],
            )
            .map_err(|error| format!("Could not update the favorite: {error}"))?;
        if changed == 0 {
            return Err("The selected library item no longer exists.".to_owned());
        }
        Ok(())
    }

    pub fn add_custom_game_directory(&self, path: &str) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT OR IGNORE INTO custom_game_directories(path, added_at_unix_ms) VALUES (?1, ?2)",
                params![path, now_unix_ms()?],
            )
            .map_err(|error| format!("Could not save the selected game directory: {error}"))?;
        Ok(())
    }

    pub fn custom_game_directories(&self) -> Result<Vec<String>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT path FROM custom_game_directories ORDER BY path")
            .map_err(|error| format!("Could not read custom game directories: {error}"))?;
        let rows = statement
            .query_map([], |row| row.get(0))
            .map_err(|error| format!("Could not read custom game directories: {error}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Could not decode a custom game directory: {error}"))
    }

    pub fn load_preferences(&self) -> Result<UserPreferences, String> {
        let connection = self.lock()?;
        let value: Option<String> = connection
            .query_row(
                "SELECT value_json FROM user_preferences WHERE key = 'application'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Could not read application preferences: {error}"))?;
        value
            .map(|json| {
                serde_json::from_str(&json)
                    .map_err(|error| format!("Saved application preferences are invalid: {error}"))
            })
            .unwrap_or_else(|| Ok(UserPreferences::default()))
    }

    pub fn save_preferences(&self, preferences: &UserPreferences) -> Result<(), String> {
        let json = serde_json::to_string(preferences)
            .map_err(|error| format!("Could not encode application preferences: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO user_preferences(key, value_json, updated_at_unix_ms) VALUES ('application', ?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at_unix_ms = excluded.updated_at_unix_ms",
                params![json, now_unix_ms()?],
            )
            .map_err(|error| format!("Could not save application preferences: {error}"))?;
        Ok(())
    }

    pub fn list_smart_modes(&self) -> Result<Vec<SmartMode>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT id, name, app_ids_json, enabled, updated_at_unix_ms FROM smart_modes ORDER BY rowid")
            .map_err(|error| format!("Could not read Smart Mode configurations: {error}"))?;
        let rows = statement
            .query_map([], read_smart_mode)
            .map_err(|error| format!("Could not read Smart Mode configurations: {error}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Could not decode a Smart Mode configuration: {error}"))
    }

    pub fn save_smart_mode(&self, id: &str, item_ids: &[String]) -> Result<(), String> {
        let json = serde_json::to_string(item_ids)
            .map_err(|error| format!("Could not encode the Smart Mode configuration: {error}"))?;
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE smart_modes SET app_ids_json = ?1, updated_at_unix_ms = ?2 WHERE id = ?3",
                params![json, now_unix_ms()?, id],
            )
            .map_err(|error| format!("Could not save the Smart Mode configuration: {error}"))?;
        if changed == 0 {
            return Err("The selected Smart Mode does not exist.".to_owned());
        }
        Ok(())
    }

    pub fn save_device_metadata(
        &self,
        architecture: &str,
        operating_system: Option<&str>,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        for (key, value) in [
            ("architecture", Some(architecture)),
            ("operatingSystem", operating_system),
        ] {
            if let Some(value) = value {
                connection
                    .execute(
                        "INSERT INTO device_configuration(key, value, updated_at_unix_ms) VALUES (?1, ?2, ?3) \
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at_unix_ms = excluded.updated_at_unix_ms",
                        params![key, value, now_unix_ms()?],
                    )
                    .map_err(|error| format!("Could not save device configuration metadata: {error}"))?;
            }
        }
        Ok(())
    }

    pub fn monitoring_config(&self) -> Result<MonitoringConfig, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT polling_interval_seconds, history_sample_interval_seconds \
                 FROM monitoring_config WHERE id = 1",
                [],
                |row| {
                    Ok(MonitoringConfig {
                        polling_interval_seconds: row.get::<_, u8>(0)?,
                        history_sample_interval_seconds: row.get::<_, u8>(1)?,
                    })
                },
            )
            .map_err(|error| format!("Could not read gaming monitor settings: {error}"))
    }

    pub fn save_monitoring_config(&self, config: &MonitoringConfig) -> Result<(), String> {
        if !(2..=10).contains(&config.polling_interval_seconds) {
            return Err(
                "The monitor polling interval must be between 2 and 10 seconds.".to_owned(),
            );
        }
        if !(5..=60).contains(&config.history_sample_interval_seconds)
            || config.history_sample_interval_seconds < config.polling_interval_seconds
        {
            return Err(
                "The history interval must be 5–60 seconds and no shorter than the polling interval."
                    .to_owned(),
            );
        }
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE monitoring_config SET polling_interval_seconds = ?1, \
                 history_sample_interval_seconds = ?2, updated_at_unix_ms = ?3 WHERE id = 1",
                params![
                    config.polling_interval_seconds,
                    config.history_sample_interval_seconds,
                    now_unix_ms()?
                ],
            )
            .map_err(|error| format!("Could not save gaming monitor settings: {error}"))?;
        Ok(())
    }

    pub fn obs_connection_settings(&self) -> Result<ObsConnectionSettings, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT host, port, allow_remote FROM obs_connection_settings WHERE id = 1",
                [],
                |row| {
                    Ok(ObsConnectionSettings {
                        host: row.get(0)?,
                        port: row.get(1)?,
                        allow_remote: row.get(2)?,
                        credential_saved: false,
                    })
                },
            )
            .map_err(|error| format!("Could not read OBS connection settings: {error}"))
    }

    pub fn save_obs_connection_settings(
        &self,
        settings: &ObsConnectionSettings,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE obs_connection_settings SET host = ?1, port = ?2, allow_remote = ?3, \
                 updated_at_unix_ms = ?4 WHERE id = 1",
                params![
                    settings.host,
                    settings.port,
                    settings.allow_remote,
                    now_unix_ms()?
                ],
            )
            .map_err(|error| format!("Could not save OBS connection settings: {error}"))?;
        Ok(())
    }

    pub fn list_stream_profiles(&self) -> Result<Vec<StreamProfile>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT profile_json FROM stream_profiles ORDER BY lower(name)")
            .map_err(|error| format!("Could not prepare the stream profile list: {error}"))?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| format!("Could not read stream profiles: {error}"))?;
        rows.map(|row| {
            let json = row.map_err(|error| format!("Could not read a stream profile: {error}"))?;
            serde_json::from_str(&json)
                .map_err(|error| format!("A saved stream profile is invalid: {error}"))
        })
        .collect()
    }

    pub fn save_stream_profile(&self, profile: &StreamProfile) -> Result<(), String> {
        let mut profile = profile.clone();
        profile.updated_at_unix_ms = now_unix_ms()?;
        let json = serde_json::to_string(&profile)
            .map_err(|error| format!("Could not encode the stream profile: {error}"))?;
        let connection = self.lock()?;
        let name_exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM stream_profiles WHERE lower(name) = lower(?1) AND id != ?2)",
                params![profile.name, profile.id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Could not validate the stream profile name: {error}"))?;
        if name_exists {
            return Err("A stream profile with this name already exists.".to_owned());
        }
        let profile_exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM stream_profiles WHERE id = ?1)",
                [&profile.id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Could not validate the stream profile: {error}"))?;
        if !profile_exists {
            let count: u32 = connection
                .query_row("SELECT COUNT(*) FROM stream_profiles", [], |row| row.get(0))
                .map_err(|error| format!("Could not count stream profiles: {error}"))?;
            if count >= 50 {
                return Err("A maximum of 50 stream profiles can be saved.".to_owned());
            }
        }
        connection
            .execute(
                "INSERT INTO stream_profiles(id, name, profile_json, updated_at_unix_ms) \
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET \
                 name = excluded.name, profile_json = excluded.profile_json, \
                 updated_at_unix_ms = excluded.updated_at_unix_ms",
                params![profile.id, profile.name, json, profile.updated_at_unix_ms],
            )
            .map_err(|error| format!("Could not save the stream profile: {error}"))?;
        Ok(())
    }

    pub fn delete_stream_profile(&self, id: &str) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute("DELETE FROM stream_profiles WHERE id = ?1", [id])
            .map_err(|error| format!("Could not delete the stream profile: {error}"))?;
        if changed == 0 {
            return Err("The selected stream profile no longer exists.".to_owned());
        }
        Ok(())
    }

    pub fn reconcile_game_sessions(
        &self,
        running_games: &[RunningGameProcess],
        unidentified_processes: &[UnidentifiedProcess],
        now: i64,
        first_monitor_pass: bool,
    ) -> Result<Vec<SessionEvent>, String> {
        let mut connection = self.lock()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Could not start a game-session update: {error}"))?;
        let mut current = HashMap::<String, (String, Vec<ProcessIdentity>)>::new();
        for process in running_games {
            let entry = current
                .entry(process.game_id.clone())
                .or_insert_with(|| (process.game_name.clone(), Vec::new()));
            let identity = ProcessIdentity {
                process_id: process.process_id,
                process_started_at_unix_ms: process.process_started_at_unix_ms,
                executable_path: process.executable_path.clone(),
            };
            if !entry.1.iter().any(|existing| existing == &identity) {
                entry.1.push(identity);
            }
        }
        for (_, identities) in current.values_mut() {
            identities.sort_by_key(|identity| identity.process_id);
        }

        let active_sessions = {
            let mut statement = transaction
                .prepare(
                    "SELECT s.id, s.game_id, COALESCE(NULLIF(s.game_name, ''), i.name, 'Unknown game'), \
                     s.started_at_unix_ms, s.process_identities_json, s.last_observed_at_unix_ms \
                     FROM game_sessions s LEFT JOIN library_items i ON i.id = s.game_id \
                     WHERE s.status = 'active'",
                )
                .map_err(|error| format!("Could not prepare active session recovery: {error}"))?;
            let rows = statement
                .query_map([], |row| {
                    let identities_json: String = row.get(4)?;
                    let identities = serde_json::from_str(&identities_json).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            4,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })?;
                    Ok(ActiveSessionRow {
                        id: row.get(0)?,
                        game_id: row.get(1)?,
                        game_name: row.get(2)?,
                        started_at_unix_ms: row.get(3)?,
                        process_identities: identities,
                        last_observed_at_unix_ms: row.get(5)?,
                    })
                })
                .map_err(|error| format!("Could not read active sessions: {error}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|error| format!("Could not decode active sessions: {error}"))?
        };

        let mut events = Vec::new();
        for active in active_sessions {
            let matching = current.get(&active.game_id).filter(|(_, identities)| {
                active.process_identities.iter().any(|old| {
                    identities
                        .iter()
                        .any(|new| process_identities_match(old, new))
                })
            });
            if let Some((game_name, identities)) = matching {
                update_active_session(&transaction, &active.id, game_name, identities, now)?;
                current.remove(&active.game_id);
                continue;
            }

            let process_still_visible_without_path = active.process_identities.iter().any(|old| {
                (!first_monitor_pass || old.process_started_at_unix_ms.is_some())
                    && unidentified_processes.iter().any(|process| {
                        process.process_id == old.process_id
                            && process.process_started_at_unix_ms == old.process_started_at_unix_ms
                    })
            });
            if process_still_visible_without_path {
                let (game_name, mut identities) =
                    current.remove(&active.game_id).unwrap_or_else(|| {
                        (active.game_name.clone(), active.process_identities.clone())
                    });
                for identity in &active.process_identities {
                    if !identities.contains(identity) {
                        identities.push(identity.clone());
                    }
                }
                update_active_session(&transaction, &active.id, &game_name, &identities, now)?;
                continue;
            }

            let interrupted = first_monitor_pass || current.contains_key(&active.game_id);
            let ended_at = if interrupted {
                active.last_observed_at_unix_ms.unwrap_or(now).min(now)
            } else {
                now
            };
            let status = if interrupted {
                GameSessionStatus::TrackingInterrupted
            } else {
                GameSessionStatus::ObservedExit
            };
            close_active_session(
                &transaction,
                &active.id,
                active.started_at_unix_ms,
                ended_at,
                status,
            )?;
            events.push(SessionEvent {
                event_type: status,
                session_id: active.id,
                game_name: active.game_name,
                occurred_at_unix_ms: ended_at,
            });
        }

        for (game_id, (game_name, identities)) in current {
            if identities.is_empty() {
                continue;
            }
            let first = &identities[0];
            let process_started_at = first
                .process_started_at_unix_ms
                .filter(|timestamp| *timestamp > 0 && *timestamp <= now);
            let started_at = process_started_at.unwrap_or(now);
            let start_source = if process_started_at.is_some() {
                SessionStartSource::ProcessStart
            } else {
                SessionStartSource::FirstObserved
            };
            let process_ids_json = serde_json::to_string(
                &identities
                    .iter()
                    .map(|identity| identity.process_id)
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| format!("Could not encode session process IDs: {error}"))?;
            let executable_paths_json = serde_json::to_string(
                &identities
                    .iter()
                    .filter_map(|identity| identity.executable_path.clone())
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| format!("Could not encode session executable paths: {error}"))?;
            let identities_json = serde_json::to_string(&identities)
                .map_err(|error| format!("Could not encode session process identities: {error}"))?;
            let id = format!(
                "{game_id}-{}-{}",
                first.process_id,
                process_started_at.unwrap_or(now)
            );
            transaction
                .execute(
                    "INSERT INTO game_sessions( \
                         id, game_id, started_at_unix_ms, ended_at_unix_ms, duration_seconds, \
                         status, start_source, process_id, game_name, process_ids_json, \
                         executable_paths_json, process_identities_json, last_observed_at_unix_ms \
                     ) VALUES (?1, ?2, ?3, NULL, NULL, 'active', ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        id,
                        game_id,
                        started_at,
                        start_source.as_db_value(),
                        first.process_id,
                        game_name,
                        process_ids_json,
                        executable_paths_json,
                        identities_json,
                        now
                    ],
                )
                .map_err(|error| format!("Could not start a game session: {error}"))?;
            events.push(SessionEvent {
                event_type: GameSessionStatus::Active,
                session_id: id,
                game_name,
                occurred_at_unix_ms: now,
            });
        }

        transaction
            .commit()
            .map_err(|error| format!("Could not commit game-session updates: {error}"))?;
        Ok(events)
    }

    pub fn active_game_sessions(&self, now: i64) -> Result<Vec<GameSession>, String> {
        self.query_game_sessions(
            "WHERE s.status = 'active' ORDER BY s.started_at_unix_ms",
            now,
        )
    }

    pub fn recent_game_sessions(&self, now: i64) -> Result<Vec<GameSession>, String> {
        self.query_game_sessions(
            "WHERE s.status != 'active' ORDER BY s.ended_at_unix_ms DESC LIMIT 20",
            now,
        )
    }

    pub fn playtime_summary(&self, now: i64) -> Result<PlaytimeSummary, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT s.game_id, COALESCE(NULLIF(s.game_name, ''), i.name, 'Unknown game'), \
                 s.started_at_unix_ms, s.ended_at_unix_ms, s.duration_seconds \
                 FROM game_sessions s LEFT JOIN library_items i ON i.id = s.game_id",
            )
            .map_err(|error| format!("Could not prepare playtime totals: {error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                ))
            })
            .map_err(|error| format!("Could not read playtime totals: {error}"))?;
        let days = now.div_euclid(86_400_000);
        let today_start = days * 86_400_000;
        let week_start = (days - (days + 3).rem_euclid(7)) * 86_400_000;
        let mut tracked_seconds = 0_u64;
        let mut today_seconds = 0_u64;
        let mut week_seconds = 0_u64;
        let mut by_game = HashMap::<String, (String, u64)>::new();
        for row in rows {
            let (game_id, name, started, ended, stored_duration) =
                row.map_err(|error| format!("Could not decode a playtime record: {error}"))?;
            let end = ended.unwrap_or(now).min(now);
            let duration = stored_duration
                .and_then(|value| u64::try_from(value).ok())
                .unwrap_or_else(|| seconds_between(started, end));
            tracked_seconds = tracked_seconds.saturating_add(duration);
            today_seconds =
                today_seconds.saturating_add(overlap_seconds(started, end, today_start, now));
            week_seconds =
                week_seconds.saturating_add(overlap_seconds(started, end, week_start, now));
            let entry = by_game.entry(game_id).or_insert((name, 0));
            entry.1 = entry.1.saturating_add(duration);
        }
        let mut most_played_games = by_game
            .into_iter()
            .map(|(game_id, (game_name, tracked_seconds))| MostPlayedGame {
                game_id,
                game_name,
                tracked_seconds,
            })
            .collect::<Vec<_>>();
        most_played_games.sort_by(|left, right| {
            right
                .tracked_seconds
                .cmp(&left.tracked_seconds)
                .then(left.game_name.cmp(&right.game_name))
        });
        most_played_games.truncate(5);
        Ok(PlaytimeSummary {
            tracked_seconds,
            today_seconds,
            week_seconds,
            most_played_games,
        })
    }

    pub fn record_performance_sample(
        &self,
        sample: &PerformanceSample,
        sample_interval_seconds: u8,
    ) -> Result<bool, String> {
        let gpu_memory_used_bytes = sample
            .gpu_memory_used_bytes
            .map(|value| sqlite_integer(value, "GPU memory usage"))
            .transpose()?;
        let gpu_memory_total_bytes = sample
            .gpu_memory_total_bytes
            .map(|value| sqlite_integer(value, "GPU memory capacity"))
            .transpose()?;
        let mut connection = self.lock()?;
        let last_sample: Option<i64> = connection
            .query_row(
                "SELECT sampled_at_unix_ms FROM performance_samples ORDER BY sampled_at_unix_ms DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Could not check performance sampling interval: {error}"))?;
        if last_sample.is_some_and(|last| {
            sample.sampled_at_unix_ms.saturating_sub(last)
                < i64::from(sample_interval_seconds) * 1000
        }) {
            return Ok(false);
        }
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Could not start a performance-history update: {error}"))?;
        transaction
            .execute(
                "INSERT INTO performance_samples( \
                     sampled_at_unix_ms, cpu_usage_percent, gpu_usage_percent, memory_usage_percent, \
                     gpu_memory_used_bytes, gpu_memory_total_bytes, gpu_temperature_celsius, \
                     download_bytes_per_second, upload_bytes_per_second \
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    sample.sampled_at_unix_ms,
                    sample.cpu_usage_percent,
                    sample.gpu_usage_percent,
                    sample.memory_usage_percent,
                    gpu_memory_used_bytes,
                    gpu_memory_total_bytes,
                    sample.gpu_temperature_celsius,
                    sample.download_bytes_per_second,
                    sample.upload_bytes_per_second
                ],
            )
            .map_err(|error| format!("Could not persist a performance sample: {error}"))?;
        let retention_cutoff = sample
            .sampled_at_unix_ms
            .saturating_sub(PERFORMANCE_RETENTION_MS);
        transaction
            .execute(
                "DELETE FROM performance_samples WHERE sampled_at_unix_ms < ?1",
                [retention_cutoff],
            )
            .map_err(|error| format!("Could not remove expired performance samples: {error}"))?;
        transaction
            .execute(
                "DELETE FROM performance_samples WHERE id NOT IN \
                 (SELECT id FROM performance_samples ORDER BY sampled_at_unix_ms DESC LIMIT ?1)",
                [MAX_PERFORMANCE_SAMPLES],
            )
            .map_err(|error| format!("Could not bound performance-history storage: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("Could not commit a performance sample: {error}"))?;
        Ok(true)
    }

    pub fn performance_history(&self, now: i64) -> Result<PerformanceHistory, String> {
        let connection = self.lock()?;
        let collection_started_at_unix_ms = connection
            .query_row(
                "SELECT MIN(sampled_at_unix_ms) FROM performance_samples",
                [],
                |row| row.get(0),
            )
            .map_err(|error| {
                format!("Could not read performance collection start time: {error}")
            })?;
        let mut statement = connection
            .prepare(
                "SELECT sampled_at_unix_ms, cpu_usage_percent, gpu_usage_percent, memory_usage_percent, \
                 gpu_memory_used_bytes, gpu_memory_total_bytes, gpu_temperature_celsius, \
                 download_bytes_per_second, upload_bytes_per_second \
                 FROM (SELECT * FROM performance_samples WHERE sampled_at_unix_ms >= ?1 \
                       ORDER BY sampled_at_unix_ms DESC LIMIT 1000) \
                 ORDER BY sampled_at_unix_ms",
            )
            .map_err(|error| format!("Could not prepare performance-history query: {error}"))?;
        let rows = statement
            .query_map([now.saturating_sub(PERFORMANCE_RETENTION_MS)], |row| {
                Ok(PerformanceSample {
                    sampled_at_unix_ms: row.get(0)?,
                    cpu_usage_percent: row.get(1)?,
                    gpu_usage_percent: row.get(2)?,
                    memory_usage_percent: row.get(3)?,
                    gpu_memory_used_bytes: row
                        .get::<_, Option<i64>>(4)?
                        .map(u64::try_from)
                        .transpose()
                        .map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                4,
                                rusqlite::types::Type::Integer,
                                Box::new(error),
                            )
                        })?,
                    gpu_memory_total_bytes: row
                        .get::<_, Option<i64>>(5)?
                        .map(u64::try_from)
                        .transpose()
                        .map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                5,
                                rusqlite::types::Type::Integer,
                                Box::new(error),
                            )
                        })?,
                    gpu_temperature_celsius: row.get(6)?,
                    download_bytes_per_second: row.get(7)?,
                    upload_bytes_per_second: row.get(8)?,
                })
            })
            .map_err(|error| format!("Could not read performance history: {error}"))?;
        Ok(PerformanceHistory {
            samples: rows
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| format!("Could not decode performance history: {error}"))?,
            collection_started_at_unix_ms,
        })
    }

    fn ensure_default_modes(&self) -> Result<(), String> {
        let connection = self.lock()?;
        for (id, name) in INITIAL_MODES {
            connection
                .execute(
                    "INSERT OR IGNORE INTO smart_modes(id, name, app_ids_json, enabled, updated_at_unix_ms) VALUES (?1, ?2, '[]', 1, ?3)",
                    params![id, name, now_unix_ms()?],
                )
                .map_err(|error| format!("Could not initialize Smart Mode configurations: {error}"))?;
        }
        Ok(())
    }

    fn query_game_sessions(&self, clause: &str, now: i64) -> Result<Vec<GameSession>, String> {
        let connection = self.lock()?;
        query_session_rows(&connection, clause, now)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.connection
            .lock()
            .map_err(|error| format!("The local database lock was poisoned: {error}"))
    }
}

fn process_identities_match(left: &ProcessIdentity, right: &ProcessIdentity) -> bool {
    if left.process_id != right.process_id
        || left.process_started_at_unix_ms != right.process_started_at_unix_ms
    {
        return false;
    }
    match (&left.executable_path, &right.executable_path) {
        (Some(left), Some(right)) => {
            #[cfg(windows)]
            {
                left.eq_ignore_ascii_case(right)
            }
            #[cfg(not(windows))]
            {
                left == right
            }
        }
        (None, None) => true,
        _ => false,
    }
}

fn update_active_session(
    transaction: &rusqlite::Transaction<'_>,
    id: &str,
    game_name: &str,
    identities: &[ProcessIdentity],
    now: i64,
) -> Result<(), String> {
    let process_ids_json = serde_json::to_string(
        &identities
            .iter()
            .map(|identity| identity.process_id)
            .collect::<Vec<_>>(),
    )
    .map_err(|error| format!("Could not encode session process IDs: {error}"))?;
    let executable_paths_json = serde_json::to_string(
        &identities
            .iter()
            .filter_map(|identity| identity.executable_path.clone())
            .collect::<Vec<_>>(),
    )
    .map_err(|error| format!("Could not encode session executable paths: {error}"))?;
    let identities_json = serde_json::to_string(identities)
        .map_err(|error| format!("Could not encode session process identities: {error}"))?;
    transaction
        .execute(
            "UPDATE game_sessions SET game_name = ?1, process_id = ?2, process_ids_json = ?3, \
             executable_paths_json = ?4, process_identities_json = ?5, last_observed_at_unix_ms = ?6 \
             WHERE id = ?7 AND status = 'active'",
            params![
                game_name,
                identities.first().map(|identity| identity.process_id),
                process_ids_json,
                executable_paths_json,
                identities_json,
                now,
                id
            ],
        )
        .map_err(|error| format!("Could not update an active game session: {error}"))?;
    Ok(())
}

fn close_active_session(
    transaction: &rusqlite::Transaction<'_>,
    id: &str,
    started_at: i64,
    ended_at: i64,
    status: GameSessionStatus,
) -> Result<(), String> {
    let duration = seconds_between(started_at, ended_at);
    transaction
        .execute(
            "UPDATE game_sessions SET ended_at_unix_ms = ?1, duration_seconds = ?2, status = ?3 \
             WHERE id = ?4 AND status = 'active'",
            params![
                ended_at,
                i64::try_from(duration).unwrap_or(i64::MAX),
                status.as_db_value(),
                id
            ],
        )
        .map_err(|error| format!("Could not close a game session: {error}"))?;
    Ok(())
}

fn query_session_rows(
    connection: &Connection,
    clause: &str,
    now: i64,
) -> Result<Vec<GameSession>, String> {
    let query = format!(
        "SELECT s.id, s.game_id, COALESCE(NULLIF(s.game_name, ''), i.name, 'Unknown game'), \
         s.started_at_unix_ms, s.ended_at_unix_ms, s.duration_seconds, s.status, s.start_source, \
         s.process_ids_json, s.executable_paths_json \
         FROM game_sessions s LEFT JOIN library_items i ON i.id = s.game_id {clause}"
    );
    let mut statement = connection
        .prepare(&query)
        .map_err(|error| format!("Could not prepare game-session history: {error}"))?;
    let rows = statement
        .query_map([], |row| read_game_session(row, now))
        .map_err(|error| format!("Could not read game-session history: {error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not decode game-session history: {error}"))
}

fn read_game_session(row: &Row<'_>, now: i64) -> rusqlite::Result<GameSession> {
    let status: String = row.get(6)?;
    let status = GameSessionStatus::from_db_value(&status).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::other("invalid game session status")),
        )
    })?;
    let start_source: String = row.get(7)?;
    let start_source = SessionStartSource::from_db_value(&start_source).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            7,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::other("invalid game session start source")),
        )
    })?;
    let process_ids_json: String = row.get(8)?;
    let process_ids = serde_json::from_str(&process_ids_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let executable_paths_json: String = row.get(9)?;
    let executable_paths = serde_json::from_str(&executable_paths_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(9, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let started_at_unix_ms: i64 = row.get(3)?;
    let ended_at_unix_ms: Option<i64> = row.get(4)?;
    let duration_seconds = row
        .get::<_, Option<i64>>(5)?
        .and_then(|seconds| u64::try_from(seconds).ok())
        .unwrap_or_else(|| seconds_between(started_at_unix_ms, ended_at_unix_ms.unwrap_or(now)));
    Ok(GameSession {
        id: row.get(0)?,
        game_id: row.get(1)?,
        game_name: row.get(2)?,
        started_at_unix_ms,
        ended_at_unix_ms,
        duration_seconds,
        status,
        start_source,
        process_ids,
        executable_paths,
    })
}

fn seconds_between(started_at: i64, ended_at: i64) -> u64 {
    u64::try_from(ended_at.saturating_sub(started_at).max(0) / 1000).unwrap_or_default()
}

fn sqlite_integer(value: u64, label: &str) -> Result<i64, String> {
    i64::try_from(value).map_err(|error| format!("{label} exceeds SQLite's integer range: {error}"))
}

fn overlap_seconds(started_at: i64, ended_at: i64, period_start: i64, period_end: i64) -> u64 {
    seconds_between(started_at.max(period_start), ended_at.min(period_end))
}

fn migrate(connection: &Connection) -> Result<(), String> {
    let mut version = connection
        .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
        .map_err(|error| format!("Could not read database schema version: {error}"))?;
    if version > 3 {
        return Err(format!(
            "Database schema version {version} is newer than this application supports."
        ));
    }
    if version == 0 {
        connection
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|error| format!("Could not start the database migration: {error}"))?;
        if let Err(error) = connection.execute_batch(include_str!("../migrations/0001_initial.sql"))
        {
            let _ = connection.execute_batch("ROLLBACK;");
            return Err(format!("Could not apply database migration 1: {error}"));
        }
        if let Err(error) = connection.execute_batch("PRAGMA user_version = 1; COMMIT;") {
            let _ = connection.execute_batch("ROLLBACK;");
            return Err(format!("Could not commit database migration 1: {error}"));
        }
        version = 1;
    }
    if version < 2 {
        connection
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|error| format!("Could not start the database migration: {error}"))?;
        if let Err(error) =
            connection.execute_batch(include_str!("../migrations/0002_gaming_intelligence.sql"))
        {
            let _ = connection.execute_batch("ROLLBACK;");
            return Err(format!("Could not apply database migration 2: {error}"));
        }
        if let Err(error) = connection.execute_batch("PRAGMA user_version = 2; COMMIT;") {
            let _ = connection.execute_batch("ROLLBACK;");
            return Err(format!("Could not commit database migration 2: {error}"));
        }
        version = 2;
    }
    if version < 3 {
        connection
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|error| format!("Could not start the database migration: {error}"))?;
        if let Err(error) =
            connection.execute_batch(include_str!("../migrations/0003_stream_studio.sql"))
        {
            let _ = connection.execute_batch("ROLLBACK;");
            return Err(format!("Could not apply database migration 3: {error}"));
        }
        if let Err(error) = connection.execute_batch("PRAGMA user_version = 3; COMMIT;") {
            let _ = connection.execute_batch("ROLLBACK;");
            return Err(format!("Could not commit database migration 3: {error}"));
        }
    }
    Ok(())
}

fn insert_item(connection: &Connection, item: &LibraryItem, is_custom: bool) -> Result<(), String> {
    let launch_target = item
        .launch_target
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| format!("Could not encode a launch target: {error}"))?;
    connection
        .execute(
            "INSERT INTO library_items( \
                 id, kind, name, category, source, source_key, install_path, executable_path, \
                 launch_target_json, installation_status, is_custom, favorite, last_seen_at_unix_ms \
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
             ON CONFLICT(id) DO UPDATE SET \
                 kind = excluded.kind, name = excluded.name, category = excluded.category, \
                 source = excluded.source, source_key = excluded.source_key, install_path = excluded.install_path, \
                 executable_path = excluded.executable_path, launch_target_json = excluded.launch_target_json, \
                 installation_status = excluded.installation_status, is_custom = excluded.is_custom, \
                 favorite = library_items.favorite, last_seen_at_unix_ms = excluded.last_seen_at_unix_ms",
            params![
                item.id,
                item.kind.as_db_value(),
                item.name,
                item.category.as_db_value(),
                item.source,
                item.source_key,
                item.install_path,
                item.executable_path,
                launch_target,
                item.installation_status.as_db_value(),
                is_custom,
                item.favorite,
                now_unix_ms()?,
            ],
        )
        .map_err(|error| format!("Could not save a library record: {error}"))?;
    Ok(())
}

fn read_item(row: &Row<'_>) -> rusqlite::Result<LibraryItem> {
    let kind: String = row.get(1)?;
    let category: String = row.get(3)?;
    let status: String = row.get(9)?;
    let launch_target: Option<String> = row.get(8)?;
    let launch_target = launch_target
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                8,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
    let launchable = launch_target.is_some();
    let playtime_minutes = row
        .get::<_, Option<i64>>(12)?
        .map(u64::try_from)
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                12,
                rusqlite::types::Type::Integer,
                Box::new(error),
            )
        })?;
    Ok(LibraryItem {
        id: row.get(0)?,
        kind: parse_db_enum(LibraryKind::from_db_value(&kind), 1)?,
        name: row.get(2)?,
        category: parse_db_enum(ApplicationCategory::from_db_value(&category), 3)?,
        source: row.get(4)?,
        source_key: row.get(5)?,
        install_path: row.get(6)?,
        executable_path: row.get(7)?,
        installation_status: parse_db_enum(InstallationStatus::from_db_value(&status), 9)?,
        is_custom: row.get(10)?,
        favorite: row.get(11)?,
        launchable,
        playtime_minutes,
        last_played_at_unix_ms: row.get(13)?,
        launch_target,
    })
}

fn parse_db_enum<T>(value: Option<T>, index: usize) -> rusqlite::Result<T> {
    value.ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::other("invalid persisted enum value")),
        )
    })
}

fn read_smart_mode(row: &Row<'_>) -> rusqlite::Result<SmartMode> {
    let app_ids_json: String = row.get(2)?;
    let app_ids = serde_json::from_str(&app_ids_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(SmartMode {
        id: row.get(0)?,
        name: row.get(1)?,
        item_ids: app_ids,
        enabled: row.get(3)?,
        updated_at_unix_ms: row.get(4)?,
    })
}

fn now_unix_ms() -> Result<i64, String> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))?
        .as_millis();
    i64::try_from(millis).map_err(|error| format!("System timestamp is out of range: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{Database, migrate};
    use crate::models::{
        ApplicationCategory, GameSessionStatus, InstallationStatus, LaunchTarget, LibraryItem,
        LibraryKind, ObsConnectionSettings, PerformanceSample, RunningGameProcess, StreamProfile,
        UnidentifiedProcess, UserPreferences,
    };

    fn item(id: &str, favorite: bool) -> LibraryItem {
        LibraryItem {
            id: id.to_owned(),
            kind: LibraryKind::Application,
            name: format!("Application {id}"),
            category: ApplicationCategory::General,
            source: "test".to_owned(),
            source_key: id.to_owned(),
            install_path: None,
            executable_path: Some("C:\\Program Files\\Test\\app.exe".to_owned()),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            favorite,
            launchable: true,
            playtime_minutes: None,
            last_played_at_unix_ms: None,
            launch_target: Some(LaunchTarget::Executable {
                path: "C:\\Program Files\\Test\\app.exe".to_owned(),
            }),
        }
    }

    fn game(id: &str) -> LibraryItem {
        LibraryItem {
            id: id.to_owned(),
            kind: LibraryKind::Game,
            name: format!("Game {id}"),
            category: ApplicationCategory::Game,
            source: "test".to_owned(),
            source_key: id.to_owned(),
            install_path: Some("C:\\Games\\Test".to_owned()),
            executable_path: Some("C:\\Games\\Test\\game.exe".to_owned()),
            installation_status: InstallationStatus::Verified,
            is_custom: false,
            favorite: false,
            launchable: true,
            playtime_minutes: None,
            last_played_at_unix_ms: None,
            launch_target: Some(LaunchTarget::Executable {
                path: "C:\\Games\\Test\\game.exe".to_owned(),
            }),
        }
    }

    fn running_game(game_id: &str, process_id: u32) -> RunningGameProcess {
        RunningGameProcess {
            game_id: game_id.to_owned(),
            game_name: format!("Game {game_id}"),
            process_id,
            process_started_at_unix_ms: Some(1_000_000),
            executable_path: Some("C:\\Games\\Test\\game.exe".to_owned()),
            matched_by: "executablePath".to_owned(),
            cpu_usage_percent: Some(20.0),
            memory_bytes: 4096,
        }
    }

    fn memory_sample(timestamp: i64) -> PerformanceSample {
        PerformanceSample {
            sampled_at_unix_ms: timestamp,
            cpu_usage_percent: Some(10.0),
            gpu_usage_percent: None,
            memory_usage_percent: Some(25.0),
            gpu_memory_used_bytes: Some(1024),
            gpu_memory_total_bytes: Some(2048),
            gpu_temperature_celsius: None,
            download_bytes_per_second: None,
            upload_bytes_per_second: None,
        }
    }

    fn stream_profile(id: &str, name: &str) -> StreamProfile {
        StreamProfile {
            id: id.to_owned(),
            name: name.to_owned(),
            title: "Test stream".to_owned(),
            description: String::new(),
            target_platform: "Local test".to_owned(),
            resolution: "1920x1080".to_owned(),
            frame_rate: 60,
            encoder: "Preference only".to_owned(),
            recording_location: String::new(),
            recording_format: "mkv".to_owned(),
            recording_quality: "High".to_owned(),
            filename_pattern: String::new(),
            updated_at_unix_ms: 0,
        }
    }

    #[test]
    fn migrations_seed_only_the_six_configured_modes() {
        let database = Database::from_connection(
            rusqlite::Connection::open_in_memory().expect("memory database opens"),
        )
        .expect("database migrates");
        let modes = database.list_smart_modes().expect("modes can be listed");
        assert_eq!(modes.len(), 6);
        assert!(modes.iter().all(|mode| mode.item_ids.is_empty()));
    }

    #[test]
    fn version_one_database_migrates_without_losing_existing_tables() {
        let connection = rusqlite::Connection::open_in_memory().expect("memory database opens");
        connection
            .execute_batch(include_str!("../migrations/0001_initial.sql"))
            .expect("version one schema is created");
        connection
            .pragma_update(None, "user_version", 1)
            .expect("version one is recorded");
        migrate(&connection).expect("current migrations succeed");
        let database = Database::from_connection(connection).expect("migrated db opens");
        assert_eq!(
            database.monitoring_config().expect("config is initialized"),
            crate::models::MonitoringConfig::default()
        );
        assert_eq!(database.list_smart_modes().expect("modes remain").len(), 6);
        assert_eq!(
            database
                .obs_connection_settings()
                .expect("OBS settings default")
                .host,
            ObsConnectionSettings::default().host
        );
    }

    #[test]
    fn stream_profiles_persist_without_credentials_and_reject_duplicate_names() {
        let database = Database::from_connection(
            rusqlite::Connection::open_in_memory().expect("memory database opens"),
        )
        .expect("database migrates");
        let profile = stream_profile("profile-1", "Gaming");
        database
            .save_stream_profile(&profile)
            .expect("profile saves");
        let profiles = database.list_stream_profiles().expect("profile loads");
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Gaming");
        assert!(profiles[0].updated_at_unix_ms > 0);
        assert!(
            database
                .save_stream_profile(&stream_profile("profile-2", "gaming"))
                .is_err()
        );
        database
            .delete_stream_profile("profile-1")
            .expect("profile deletes");
        assert!(
            database
                .list_stream_profiles()
                .expect("profile list")
                .is_empty()
        );
    }

    #[test]
    fn sessions_group_multiple_instances_and_close_once_without_double_counting() {
        let database = Database::from_connection(
            rusqlite::Connection::open_in_memory().expect("memory database opens"),
        )
        .expect("database migrates");
        database
            .add_custom_item(&game("game-1"))
            .expect("game is persisted");
        let mut second_instance = running_game("game-1", 42);
        second_instance.process_started_at_unix_ms = Some(1_010_000);
        let started = database
            .reconcile_game_sessions(
                &[running_game("game-1", 41), second_instance.clone()],
                &[],
                1_020_000,
                true,
            )
            .expect("session starts");
        assert_eq!(started.len(), 1);
        assert_eq!(started[0].event_type, GameSessionStatus::Active);

        let continued = database
            .reconcile_game_sessions(
                &[running_game("game-1", 41), second_instance.clone()],
                &[],
                1_030_000,
                false,
            )
            .expect("session continues");
        assert!(continued.is_empty());
        let active = database
            .active_game_sessions(1_030_000)
            .expect("active session is readable");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].process_ids, vec![41, 42]);
        database
            .reconcile_game_sessions(&[second_instance], &[], 1_035_000, false)
            .expect("one remaining instance keeps the session open");

        let ended = database
            .reconcile_game_sessions(&[], &[], 1_040_000, false)
            .expect("session closes");
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].event_type, GameSessionStatus::ObservedExit);
        let history = database
            .recent_game_sessions(1_040_000)
            .expect("session history is readable");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].duration_seconds, 40);
        assert_eq!(history[0].process_ids, vec![42]);
        let totals = database
            .playtime_summary(1_040_000)
            .expect("playtime summary is available");
        assert_eq!(totals.tracked_seconds, 40);
        assert_eq!(totals.most_played_games[0].tracked_seconds, 40);
    }

    #[test]
    fn restart_recovery_excludes_unobserved_gap_when_game_is_gone() {
        let database = Database::from_connection(
            rusqlite::Connection::open_in_memory().expect("memory database opens"),
        )
        .expect("database migrates");
        database
            .add_custom_item(&game("game-2"))
            .expect("game is persisted");
        database
            .reconcile_game_sessions(&[running_game("game-2", 7)], &[], 1_010_000, true)
            .expect("session starts");
        let events = database
            .reconcile_game_sessions(&[], &[], 9_000_000, true)
            .expect("stale session is recovered");
        assert_eq!(events[0].event_type, GameSessionStatus::TrackingInterrupted);
        let history = database
            .recent_game_sessions(9_000_000)
            .expect("session history is available");
        assert_eq!(history[0].ended_at_unix_ms, Some(1_010_000));
        assert_eq!(history[0].duration_seconds, 10);
    }

    #[test]
    fn inaccessible_process_path_does_not_close_a_matching_session() {
        let database = Database::from_connection(
            rusqlite::Connection::open_in_memory().expect("memory database opens"),
        )
        .expect("database migrates");
        database
            .add_custom_item(&game("game-3"))
            .expect("game is persisted");
        database
            .reconcile_game_sessions(&[running_game("game-3", 8)], &[], 1_010_000, true)
            .expect("session starts");

        let events = database
            .reconcile_game_sessions(
                &[],
                &[UnidentifiedProcess {
                    process_id: 8,
                    process_started_at_unix_ms: Some(1_000_000),
                }],
                1_020_000,
                false,
            )
            .expect("path-unavailable process is reconciled");

        assert!(events.is_empty());
        let active = database
            .active_game_sessions(1_020_000)
            .expect("active session remains readable");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].duration_seconds, 20);
    }

    #[test]
    fn monitoring_settings_are_validated_and_performance_samples_are_bounded_by_age() {
        let database = Database::from_connection(
            rusqlite::Connection::open_in_memory().expect("memory database opens"),
        )
        .expect("database migrates");
        let invalid_polling = crate::models::MonitoringConfig {
            polling_interval_seconds: 1,
            ..crate::models::MonitoringConfig::default()
        };
        assert!(database.save_monitoring_config(&invalid_polling).is_err());
        let invalid_sampling = crate::models::MonitoringConfig {
            polling_interval_seconds: 10,
            history_sample_interval_seconds: 5,
        };
        assert!(database.save_monitoring_config(&invalid_sampling).is_err());

        let now = 2_000_000_000_i64;
        assert!(
            database
                .record_performance_sample(&memory_sample(now - 8 * 24 * 60 * 60 * 1000), 5)
                .expect("old sample is accepted before cleanup")
        );
        assert!(
            database
                .record_performance_sample(&memory_sample(now), 5)
                .expect("new sample is retained")
        );
        assert!(
            !database
                .record_performance_sample(&memory_sample(now + 1000), 5)
                .expect("too-frequent sample is skipped")
        );
        let history = database
            .performance_history(now)
            .expect("bounded history is available");
        assert_eq!(history.samples.len(), 1);
        assert_eq!(history.collection_started_at_unix_ms, Some(now));
        assert_eq!(history.samples[0].gpu_memory_used_bytes, Some(1024));
        assert_eq!(history.samples[0].gpu_usage_percent, None);
    }

    #[test]
    fn discovered_refresh_preserves_favorites_and_preferences_persist() {
        let path = std::env::temp_dir().join(format!(
            "elqyro-test-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock is valid")
                .as_nanos()
        ));
        let first = Database::open(&path).expect("database opens");
        first
            .replace_discovered_items(
                LibraryKind::Application,
                &[item("test-app", false), item("stale-app", false)],
            )
            .expect("first discovery is saved");
        first
            .set_favorite("test-app", true)
            .expect("favorite is saved");
        first
            .replace_discovered_items(LibraryKind::Application, &[item("test-app", false)])
            .expect("second discovery updates the saved records");
        first
            .save_preferences(&UserPreferences {
                accent: Some("violet".to_owned()),
                ..UserPreferences::default()
            })
            .expect("preferences are saved");
        drop(first);

        let reopened = Database::open(&path).expect("database reopens");
        let items = reopened
            .list_items(LibraryKind::Application)
            .expect("items are listed");
        assert_eq!(items.len(), 1);
        assert!(items[0].favorite);
        assert_eq!(items[0].id, "test-app");
        assert!(matches!(
            items[0].launch_target,
            Some(LaunchTarget::Executable { .. })
        ));
        assert_eq!(
            reopened
                .load_preferences()
                .expect("preferences load")
                .accent,
            Some("violet".to_owned())
        );
        drop(reopened);
        std::fs::remove_file(path).expect("temporary database is removed");
    }
}

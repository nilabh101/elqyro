use crate::models::{
    ApplicationCategory, InstallationStatus, LibraryItem, LibraryKind, SmartMode, UserPreferences,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashSet;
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

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.connection
            .lock()
            .map_err(|error| format!("The local database lock was poisoned: {error}"))
    }
}

fn migrate(connection: &Connection) -> Result<(), String> {
    let version = connection
        .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
        .map_err(|error| format!("Could not read database schema version: {error}"))?;
    if version > 1 {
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
    use super::Database;
    use crate::models::{
        ApplicationCategory, InstallationStatus, LaunchTarget, LibraryItem, LibraryKind,
        UserPreferences,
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

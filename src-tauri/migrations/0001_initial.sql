CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY
);

CREATE TABLE library_items (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('application', 'game')),
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    source TEXT NOT NULL,
    source_key TEXT NOT NULL,
    install_path TEXT,
    executable_path TEXT,
    launch_target_json TEXT,
    installation_status TEXT NOT NULL CHECK (
        installation_status IN ('verified', 'metadataOnly', 'shortcutOnly')
    ),
    is_custom INTEGER NOT NULL DEFAULT 0 CHECK (is_custom IN (0, 1)),
    favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
    last_seen_at_unix_ms INTEGER NOT NULL,
    UNIQUE (kind, source, source_key)
);

CREATE INDEX library_items_kind ON library_items(kind);
CREATE INDEX library_items_favorite ON library_items(favorite);

CREATE TABLE custom_game_directories (
    path TEXT PRIMARY KEY NOT NULL,
    added_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE user_preferences (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE game_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    game_id TEXT NOT NULL,
    started_at_unix_ms INTEGER NOT NULL,
    ended_at_unix_ms INTEGER,
    duration_seconds INTEGER
);

CREATE INDEX game_sessions_game_id ON game_sessions(game_id);

CREATE TABLE smart_modes (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    app_ids_json TEXT NOT NULL DEFAULT '[]',
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE device_configuration (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

INSERT INTO schema_migrations(version) VALUES (1);

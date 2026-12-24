CREATE TABLE obs_connection_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    host TEXT NOT NULL,
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    allow_remote INTEGER NOT NULL DEFAULT 0 CHECK (allow_remote IN (0, 1)),
    updated_at_unix_ms INTEGER NOT NULL
);

INSERT INTO obs_connection_settings (id, host, port, allow_remote, updated_at_unix_ms)
VALUES (1, '127.0.0.1', 4455, 0, 0);

CREATE TABLE stream_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    profile_json TEXT NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE UNIQUE INDEX stream_profiles_name ON stream_profiles(lower(name));

INSERT INTO schema_migrations(version) VALUES (3);

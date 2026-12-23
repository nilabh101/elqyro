ALTER TABLE game_sessions ADD COLUMN status TEXT NOT NULL DEFAULT 'trackingInterrupted'
    CHECK (status IN ('active', 'observedExit', 'trackingInterrupted'));
ALTER TABLE game_sessions ADD COLUMN start_source TEXT NOT NULL DEFAULT 'firstObserved'
    CHECK (start_source IN ('processStart', 'firstObserved'));
ALTER TABLE game_sessions ADD COLUMN process_id INTEGER;
ALTER TABLE game_sessions ADD COLUMN game_name TEXT NOT NULL DEFAULT '';
ALTER TABLE game_sessions ADD COLUMN process_ids_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE game_sessions ADD COLUMN executable_paths_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE game_sessions ADD COLUMN process_identities_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE game_sessions ADD COLUMN last_observed_at_unix_ms INTEGER;

UPDATE game_sessions
SET status = CASE WHEN ended_at_unix_ms IS NULL THEN 'trackingInterrupted' ELSE 'observedExit' END;

CREATE INDEX game_sessions_status ON game_sessions(status);
CREATE INDEX game_sessions_started_at ON game_sessions(started_at_unix_ms);

CREATE TABLE performance_samples (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sampled_at_unix_ms INTEGER NOT NULL UNIQUE,
    cpu_usage_percent REAL,
    gpu_usage_percent REAL,
    memory_usage_percent REAL,
    gpu_memory_used_bytes INTEGER,
    gpu_memory_total_bytes INTEGER,
    gpu_temperature_celsius INTEGER,
    download_bytes_per_second REAL,
    upload_bytes_per_second REAL
);

CREATE INDEX performance_samples_sampled_at ON performance_samples(sampled_at_unix_ms);

CREATE TABLE monitoring_config (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    polling_interval_seconds INTEGER NOT NULL CHECK (polling_interval_seconds BETWEEN 2 AND 10),
    history_sample_interval_seconds INTEGER NOT NULL CHECK (history_sample_interval_seconds BETWEEN 5 AND 60),
    updated_at_unix_ms INTEGER NOT NULL
);

INSERT INTO monitoring_config (
    id, polling_interval_seconds, history_sample_interval_seconds, updated_at_unix_ms
) VALUES (1, 3, 10, 0);

INSERT INTO schema_migrations(version) VALUES (2);

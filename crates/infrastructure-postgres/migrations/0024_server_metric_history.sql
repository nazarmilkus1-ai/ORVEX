CREATE TABLE server_metric_samples (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    online_players INTEGER NOT NULL,
    max_players INTEGER NOT NULL,
    tps DOUBLE PRECISION,
    mspt DOUBLE PRECISION,
    memory_used_bytes BIGINT,
    memory_max_bytes BIGINT,
    uptime_seconds BIGINT
);

CREATE INDEX server_metric_samples_server_recorded_idx
    ON server_metric_samples (server_id, recorded_at DESC);

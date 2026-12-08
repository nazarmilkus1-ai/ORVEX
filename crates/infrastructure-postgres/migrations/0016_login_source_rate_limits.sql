CREATE TABLE identity_login_source_limits (
    source_hash BYTEA PRIMARY KEY CHECK (octet_length(source_hash) = 32),
    window_started_at TIMESTAMPTZ NOT NULL,
    failure_count INTEGER NOT NULL CHECK (failure_count >= 1),
    blocked_until TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX identity_login_source_limits_updated_at_idx
    ON identity_login_source_limits (updated_at);

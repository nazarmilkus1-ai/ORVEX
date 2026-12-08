CREATE TABLE identity_login_attempt_limits (
    email_hash BYTEA PRIMARY KEY CHECK (octet_length(email_hash) = 32),
    window_started_at TIMESTAMPTZ NOT NULL,
    failure_count INTEGER NOT NULL CHECK (failure_count >= 1),
    blocked_until TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX identity_login_attempt_limits_updated_at_idx
    ON identity_login_attempt_limits (updated_at);

-- Throttle public account registration by the HMAC-hashed client source.
CREATE TABLE identity_registration_source_limits (
    source_hash BYTEA PRIMARY KEY CHECK (octet_length(source_hash) = 32),
    window_started_at TIMESTAMPTZ NOT NULL,
    request_count INTEGER NOT NULL CHECK (request_count >= 1),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX identity_registration_source_limits_updated_at_idx
    ON identity_registration_source_limits (updated_at);

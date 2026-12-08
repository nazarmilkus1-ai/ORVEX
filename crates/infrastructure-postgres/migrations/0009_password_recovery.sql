-- Password recovery and bounded email-trigger throttling.
ALTER TABLE users
    ADD COLUMN password_changed_at TIMESTAMPTZ;

CREATE TABLE password_reset_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX password_reset_tokens_user_idx
    ON password_reset_tokens (user_id, expires_at DESC);

-- Per-address and per-action cooldown: one request per minute, at most five per day.
-- Store only a hash of the normalized address.
CREATE TABLE identity_email_request_limits (
    action VARCHAR(32) NOT NULL,
    email_hash BYTEA NOT NULL,
    window_started_at TIMESTAMPTZ NOT NULL,
    request_count INTEGER NOT NULL DEFAULT 1,
    last_requested_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT identity_email_request_limits_action_check
        CHECK (action IN ('email_verification', 'password_reset')),
    CONSTRAINT identity_email_request_limits_count_check
        CHECK (request_count BETWEEN 1 AND 5),
    PRIMARY KEY (action, email_hash)
);

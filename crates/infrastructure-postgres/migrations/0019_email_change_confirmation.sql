-- One-time, short-lived confirmation tokens for changing a user's primary email.
CREATE TABLE email_change_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    new_email TEXT NOT NULL,
    new_email_normalized TEXT NOT NULL,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT email_change_tokens_hash_length
        CHECK (octet_length(token_hash) = 32),
    CONSTRAINT email_change_tokens_email_not_blank
        CHECK (length(btrim(new_email_normalized)) > 0)
);

CREATE INDEX email_change_tokens_user_idx
    ON email_change_tokens (user_id, created_at DESC);

CREATE UNIQUE INDEX email_change_tokens_pending_email_unique
    ON email_change_tokens (new_email_normalized)
    WHERE consumed_at IS NULL;

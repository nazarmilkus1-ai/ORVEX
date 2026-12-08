CREATE TABLE user_totp_authenticators (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    secret_nonce BYTEA NOT NULL CHECK (octet_length(secret_nonce) = 12),
    secret_ciphertext BYTEA NOT NULL,
    enabled_at TIMESTAMPTZ,
    last_accepted_step BIGINT CHECK (last_accepted_step IS NULL OR last_accepted_step >= 0),
    expires_at TIMESTAMPTZ NOT NULL DEFAULT (NOW() + INTERVAL '15 minutes'),
    enrollment_attempts INTEGER NOT NULL DEFAULT 0 CHECK (enrollment_attempts >= 0 AND enrollment_attempts <= 5),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE user_totp_recovery_codes (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_hash BYTEA NOT NULL CHECK (octet_length(code_hash) = 32),
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, code_hash)
);

CREATE INDEX user_totp_recovery_codes_available_idx
    ON user_totp_recovery_codes (user_id, created_at)
    WHERE used_at IS NULL;

CREATE TABLE identity_2fa_challenges (
    id UUID PRIMARY KEY,
    token_hash BYTEA NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    user_agent TEXT CHECK (user_agent IS NULL OR length(user_agent) <= 512),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0 AND attempts <= 5),
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX identity_2fa_challenges_expiry_idx
    ON identity_2fa_challenges (expires_at)
    WHERE consumed_at IS NULL;

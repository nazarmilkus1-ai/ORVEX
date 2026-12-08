-- External provider identities and one-time OAuth state/ticket storage.
CREATE TABLE external_identities (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(16) NOT NULL,
    provider_subject VARCHAR(255) NOT NULL,
    provider_email TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT external_identities_provider_check
        CHECK (provider IN ('google', 'discord', 'telegram')),
    CONSTRAINT external_identities_subject_not_blank
        CHECK (length(btrim(provider_subject)) > 0),
    CONSTRAINT external_identities_provider_subject_unique
        UNIQUE (provider, provider_subject),
    CONSTRAINT external_identities_user_provider_unique
        UNIQUE (user_id, provider)
);

CREATE INDEX external_identities_user_idx
    ON external_identities (user_id, created_at DESC);

CREATE TABLE oauth_authorization_states (
    id UUID PRIMARY KEY,
    provider VARCHAR(16) NOT NULL
        CHECK (provider IN ('google', 'discord', 'telegram')),
    state_hash BYTEA NOT NULL UNIQUE,
    nonce TEXT NOT NULL,
    pkce_verifier TEXT NOT NULL,
    link_user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT oauth_state_hash_length CHECK (octet_length(state_hash) = 32)
);

CREATE INDEX oauth_authorization_states_expiry_idx
    ON oauth_authorization_states (expires_at)
    WHERE consumed_at IS NULL;

CREATE TABLE oauth_login_tickets (
    id UUID PRIMARY KEY,
    token_hash BYTEA NOT NULL UNIQUE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_agent TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT oauth_ticket_hash_length CHECK (octet_length(token_hash) = 32),
    CONSTRAINT oauth_ticket_user_agent_length
        CHECK (user_agent IS NULL OR length(user_agent) <= 512)
);

CREATE INDEX oauth_login_tickets_expiry_idx
    ON oauth_login_tickets (expires_at)
    WHERE consumed_at IS NULL;

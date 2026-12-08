ALTER TABLE servers
    ADD COLUMN agent_connection_id UUID,
    ADD COLUMN last_seen_at TIMESTAMPTZ,
    ADD COLUMN agent_version VARCHAR(64),
    ADD COLUMN paper_version VARCHAR(128),
    ADD COLUMN minecraft_version VARCHAR(64),
    ADD COLUMN java_version VARCHAR(64),
    ADD COLUMN protocol_version INTEGER;

CREATE TABLE server_pairing_tokens (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL,
    server_id UUID NOT NULL,
    token_hash BYTEA NOT NULL UNIQUE,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT server_pairing_tokens_hash_length CHECK (octet_length(token_hash) = 32),
    CONSTRAINT server_pairing_tokens_server_fk
        FOREIGN KEY (account_id, server_id)
        REFERENCES servers(account_id, id) ON DELETE CASCADE
);

CREATE INDEX server_pairing_tokens_server_active_idx
    ON server_pairing_tokens (server_id, expires_at DESC)
    WHERE consumed_at IS NULL;

CREATE TABLE server_agent_credentials (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    CONSTRAINT server_agent_credentials_hash_length CHECK (octet_length(token_hash) = 32)
);

CREATE INDEX server_agent_credentials_server_active_idx
    ON server_agent_credentials (server_id, created_at DESC)
    WHERE revoked_at IS NULL;

CREATE TABLE server_agent_state (
    server_id UUID PRIMARY KEY REFERENCES servers(id) ON DELETE CASCADE,
    capabilities JSONB NOT NULL DEFAULT '[]'::jsonb,
    current_status JSONB,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT server_agent_state_capabilities_array
        CHECK (jsonb_typeof(capabilities) = 'array')
);

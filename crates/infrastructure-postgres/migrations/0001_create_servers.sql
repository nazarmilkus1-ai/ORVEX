CREATE TABLE servers (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL,
    name VARCHAR(64) NOT NULL,
    connection_state VARCHAR(16) NOT NULL DEFAULT 'offline',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT servers_account_id_id_unique UNIQUE (account_id, id),
    CONSTRAINT servers_name_not_blank CHECK (length(btrim(name)) > 0),
    CONSTRAINT servers_connection_state_check
        CHECK (connection_state IN ('offline', 'reconnecting', 'online', 'error', 'stale'))
);

CREATE INDEX servers_account_id_created_at_idx
    ON servers (account_id, created_at DESC);

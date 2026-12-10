ALTER TABLE servers
    ADD COLUMN last_player_snapshot_at TIMESTAMPTZ,
    ADD COLUMN last_player_snapshot_id UUID;

CREATE TABLE server_players (
    server_id UUID NOT NULL,
    account_id UUID NOT NULL,
    player_uuid UUID NOT NULL,
    username VARCHAR(16) NOT NULL,
    first_seen_at TIMESTAMPTZ NOT NULL,
    last_seen_at TIMESTAMPTZ NOT NULL,
    online BOOLEAN NOT NULL DEFAULT TRUE,
    connection_id UUID NOT NULL,
    last_snapshot_id UUID NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (server_id, player_uuid),
    CONSTRAINT server_players_server_account_fk
        FOREIGN KEY (account_id, server_id)
        REFERENCES servers(account_id, id) ON DELETE CASCADE,
    CONSTRAINT server_players_username_check
        CHECK (username ~ '^[A-Za-z0-9_]{1,16}$')
);

CREATE INDEX server_players_account_server_online_idx
    ON server_players (account_id, server_id, username)
    WHERE online = TRUE;

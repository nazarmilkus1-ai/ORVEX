CREATE UNIQUE INDEX server_pairing_tokens_one_pending_per_server
    ON server_pairing_tokens (server_id)
    WHERE consumed_at IS NULL;

CREATE UNIQUE INDEX server_agent_credentials_one_active_per_server
    ON server_agent_credentials (server_id)
    WHERE revoked_at IS NULL;

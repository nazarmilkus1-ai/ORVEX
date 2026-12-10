CREATE TABLE server_logs (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_id UUID NOT NULL,
    account_id UUID NOT NULL,
    server_id UUID NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL,
    level VARCHAR(8) NOT NULL,
    logger VARCHAR(128) NOT NULL,
    message TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT server_logs_server_event_unique UNIQUE (server_id, event_id),
    CONSTRAINT server_logs_server_account_fk
        FOREIGN KEY (account_id, server_id)
        REFERENCES servers(account_id, id) ON DELETE CASCADE,
    CONSTRAINT server_logs_level_check
        CHECK (level IN ('INFO', 'WARN', 'ERROR', 'DEBUG')),
    CONSTRAINT server_logs_logger_not_blank
        CHECK (length(btrim(logger)) > 0),
    CONSTRAINT server_logs_message_not_blank
        CHECK (length(btrim(message)) > 0),
    CONSTRAINT server_logs_message_size_check
        CHECK (octet_length(message) <= 2048)
);

CREATE INDEX server_logs_server_id_id_desc_idx
    ON server_logs (server_id, id DESC);

CREATE INDEX server_logs_account_server_id_desc_idx
    ON server_logs (account_id, server_id, id DESC);

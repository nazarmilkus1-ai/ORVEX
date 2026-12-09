ALTER TABLE server_commands
    ADD COLUMN last_delivery_at TIMESTAMPTZ,
    ADD COLUMN delivery_attempts INTEGER NOT NULL DEFAULT 0;

ALTER TABLE server_commands
    DROP CONSTRAINT server_commands_status_check;

ALTER TABLE server_commands
    ADD CONSTRAINT server_commands_status_check CHECK (
        status IN ('queued', 'sent', 'running', 'succeeded', 'failed', 'expired', 'unknown')
    );

ALTER TABLE server_commands
    ADD CONSTRAINT server_commands_delivery_attempts_check CHECK (delivery_attempts >= 0);

CREATE INDEX server_commands_delivery_idx
    ON server_commands (server_id, last_delivery_at, created_at)
    WHERE status IN ('queued', 'sent', 'running');

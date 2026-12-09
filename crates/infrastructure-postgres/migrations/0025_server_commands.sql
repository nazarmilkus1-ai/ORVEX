CREATE TABLE server_commands (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    server_id UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    command VARCHAR(256) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'queued',
    result_message VARCHAR(512),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    dispatched_at TIMESTAMPTZ,
    started_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ NOT NULL DEFAULT (NOW() + INTERVAL '60 seconds'),
    CONSTRAINT server_commands_command_not_blank CHECK (length(btrim(command)) > 0),
    CONSTRAINT server_commands_status_check CHECK (
        status IN ('queued', 'sent', 'running', 'succeeded', 'failed', 'expired')
    )
);

CREATE INDEX server_commands_server_created_idx
    ON server_commands (server_id, created_at DESC);

CREATE INDEX server_commands_queued_idx
    ON server_commands (server_id, created_at)
    WHERE status = 'queued';

INSERT INTO permissions (permission_key, description)
VALUES ('commands.execute', 'Execute Minecraft commands on connected Paper servers')
ON CONFLICT (permission_key) DO UPDATE
SET description = EXCLUDED.description;

INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'commands.execute'
FROM roles
WHERE is_owner
ON CONFLICT DO NOTHING;

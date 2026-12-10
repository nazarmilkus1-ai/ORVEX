-- Durable, account-scoped player moderation actions.
INSERT INTO permissions (permission_key, description)
VALUES ('moderation.read', 'View player moderation history')
ON CONFLICT (permission_key) DO NOTHING;

-- Existing Owner roles retain the complete administrative permission set.
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'moderation.read'
FROM roles
WHERE is_owner = TRUE
ON CONFLICT DO NOTHING;

CREATE TABLE moderation_actions (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    server_id UUID NOT NULL,
    actor_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    player_uuid UUID NOT NULL,
    action VARCHAR(16) NOT NULL,
    reason VARCHAR(256),
    expires_at TIMESTAMPTZ,
    status VARCHAR(16) NOT NULL DEFAULT 'queued',
    result_code VARCHAR(64),
    result_message VARCHAR(512),
    delivery_attempts INTEGER NOT NULL DEFAULT 0,
    last_delivery_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    dispatched_at TIMESTAMPTZ,
    started_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    CONSTRAINT moderation_actions_server_account_fk
        FOREIGN KEY (account_id, server_id)
        REFERENCES servers(account_id, id) ON DELETE CASCADE,
    CONSTRAINT moderation_actions_actor_account_fk
        FOREIGN KEY (account_id, actor_user_id)
        REFERENCES account_memberships(account_id, user_id) ON DELETE RESTRICT,
    CONSTRAINT moderation_actions_action_check
        CHECK (action IN ('kick', 'ban', 'unban')),
    CONSTRAINT moderation_actions_status_check
        CHECK (status IN ('queued', 'sent', 'running', 'succeeded', 'failed', 'expired', 'unknown')),
    CONSTRAINT moderation_actions_reason_check
        CHECK (
            (action = 'unban')
            OR (reason IS NOT NULL AND length(btrim(reason)) > 0)
        ),
    CONSTRAINT moderation_actions_expiry_check
        CHECK (expires_at IS NULL OR action = 'ban'),
    CONSTRAINT moderation_actions_delivery_attempts_check
        CHECK (delivery_attempts >= 0),
    CONSTRAINT moderation_actions_result_message_size_check
        CHECK (result_message IS NULL OR octet_length(result_message) <= 512)
);

CREATE INDEX moderation_actions_account_server_created_idx
    ON moderation_actions (account_id, server_id, created_at DESC, id DESC);

CREATE INDEX moderation_actions_delivery_idx
    ON moderation_actions (server_id, last_delivery_at, created_at)
    WHERE status IN ('queued', 'sent', 'running');

CREATE INDEX moderation_actions_player_history_idx
    ON moderation_actions (account_id, server_id, player_uuid, created_at DESC);

-- Bound moderation action admission for each actor and server.
CREATE TABLE moderation_action_rate_limits (
    account_id UUID NOT NULL,
    server_id UUID NOT NULL,
    actor_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    window_started_at TIMESTAMPTZ NOT NULL,
    request_count INTEGER NOT NULL CHECK (request_count >= 1),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (account_id, server_id, actor_user_id),
    CONSTRAINT moderation_action_rate_limits_server_fk
        FOREIGN KEY (account_id, server_id)
        REFERENCES servers(account_id, id) ON DELETE CASCADE
);

CREATE INDEX moderation_action_rate_limits_updated_at_idx
    ON moderation_action_rate_limits (updated_at);

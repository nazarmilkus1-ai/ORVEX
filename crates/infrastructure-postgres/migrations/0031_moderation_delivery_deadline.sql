ALTER TABLE moderation_actions
    ADD COLUMN delivery_expires_at TIMESTAMPTZ NOT NULL
    DEFAULT (NOW() + INTERVAL '5 minutes');

CREATE INDEX moderation_actions_delivery_deadline_idx
    ON moderation_actions (server_id, delivery_expires_at)
    WHERE status IN ('queued', 'sent', 'running');

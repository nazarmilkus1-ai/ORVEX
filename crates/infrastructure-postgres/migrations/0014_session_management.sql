ALTER TABLE refresh_sessions
    ADD COLUMN user_agent TEXT,
    ADD COLUMN last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

ALTER TABLE refresh_sessions
    ADD CONSTRAINT refresh_sessions_user_agent_length
    CHECK (user_agent IS NULL OR char_length(user_agent) <= 512);

INSERT INTO permissions (permission_key, description) VALUES
    ('sessions.read', 'View active account sessions'),
    ('sessions.manage', 'Revoke active account sessions')
ON CONFLICT (permission_key) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.permission_key
FROM roles r
CROSS JOIN permissions p
WHERE r.is_owner AND p.permission_key IN ('sessions.read', 'sessions.manage')
ON CONFLICT DO NOTHING;

CREATE INDEX refresh_sessions_account_user_active_idx
    ON refresh_sessions (account_id, user_id, last_seen_at DESC)
    WHERE revoked_at IS NULL;

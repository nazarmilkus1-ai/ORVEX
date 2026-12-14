-- Bind OAuth account-linking state to the authenticated session that initiated it.
-- Invalidate pending legacy link states that do not carry a session binding.
UPDATE oauth_authorization_states
SET consumed_at = NOW()
WHERE link_user_id IS NOT NULL AND consumed_at IS NULL;

ALTER TABLE oauth_authorization_states
    ADD COLUMN link_session_id UUID REFERENCES refresh_sessions(id) ON DELETE CASCADE;

ALTER TABLE oauth_authorization_states
    ADD CONSTRAINT oauth_link_state_session_binding
    CHECK ((link_user_id IS NULL) = (link_session_id IS NULL));

CREATE INDEX oauth_authorization_states_link_session_idx
    ON oauth_authorization_states (link_session_id)
    WHERE link_session_id IS NOT NULL AND consumed_at IS NULL;

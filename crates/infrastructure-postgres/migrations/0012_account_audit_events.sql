-- Account-wide audit trail for role and permission administration.
CREATE TABLE account_audit_events (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    actor_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    action VARCHAR(100) NOT NULL,
    target_type VARCHAR(50) NOT NULL,
    target_id TEXT,
    details JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT account_audit_action_not_blank CHECK (length(btrim(action)) > 0),
    CONSTRAINT account_audit_target_type_not_blank CHECK (length(btrim(target_type)) > 0)
);
CREATE INDEX account_audit_events_account_created_idx
    ON account_audit_events (account_id, created_at DESC, id DESC);

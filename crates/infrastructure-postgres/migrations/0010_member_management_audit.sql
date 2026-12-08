-- Immutable audit trail for account member lifecycle changes.
CREATE TABLE account_member_audit_events (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    actor_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    target_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    action VARCHAR(64) NOT NULL,
    reason VARCHAR(500) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT account_member_audit_action_check
        CHECK (action IN ('member.suspended', 'member.reactivated', 'member.removed')),
    CONSTRAINT account_member_audit_reason_not_blank
        CHECK (length(btrim(reason)) > 0)
);
CREATE INDEX account_member_audit_account_created_idx
    ON account_member_audit_events (account_id, created_at DESC);

-- Account invitations are single-use, email-bound and scoped to one account.
CREATE TABLE account_invitations (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    email_normalized TEXT NOT NULL,
    invited_by_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    role_id UUID,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    accepted_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT account_invitations_email_not_blank CHECK (length(btrim(email_normalized)) > 0),
    CONSTRAINT account_invitations_lifecycle_check CHECK (
        NOT (accepted_at IS NOT NULL AND revoked_at IS NOT NULL)
    ),
    CONSTRAINT account_invitations_role_fk
        FOREIGN KEY (account_id, role_id)
        REFERENCES roles(account_id, id) ON DELETE SET NULL (role_id)
);

CREATE UNIQUE INDEX account_invitations_pending_email_unique
    ON account_invitations (account_id, email_normalized)
    WHERE accepted_at IS NULL AND revoked_at IS NULL;
CREATE INDEX account_invitations_account_created_idx
    ON account_invitations (account_id, created_at DESC);
CREATE INDEX account_invitations_expiry_idx
    ON account_invitations (expires_at)
    WHERE accepted_at IS NULL AND revoked_at IS NULL;

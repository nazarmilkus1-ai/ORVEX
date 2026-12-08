-- Identity and account-scoped authorization foundation.
CREATE TABLE users (
    id UUID PRIMARY KEY,
    email TEXT NOT NULL,
    email_normalized TEXT NOT NULL UNIQUE,
    display_name VARCHAR(80) NOT NULL,
    password_hash TEXT NOT NULL,
    email_verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT users_email_not_blank CHECK (length(btrim(email_normalized)) > 0),
    CONSTRAINT users_display_name_not_blank CHECK (length(btrim(display_name)) > 0)
);

CREATE TABLE accounts (
    id UUID PRIMARY KEY,
    name VARCHAR(80) NOT NULL,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT accounts_name_not_blank CHECK (length(btrim(name)) > 0)
);

CREATE TABLE account_memberships (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT account_memberships_status_check CHECK (status IN ('active', 'suspended')),
    CONSTRAINT account_memberships_account_user_unique UNIQUE (account_id, user_id),
    CONSTRAINT account_memberships_account_id_id_unique UNIQUE (account_id, id)
);

CREATE TABLE roles (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    name VARCHAR(64) NOT NULL,
    is_owner BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT roles_account_id_id_unique UNIQUE (account_id, id),
    CONSTRAINT roles_name_not_blank CHECK (length(btrim(name)) > 0)
);
CREATE UNIQUE INDEX roles_account_name_unique ON roles (account_id, lower(name));
CREATE UNIQUE INDEX roles_one_owner_per_account ON roles (account_id) WHERE is_owner;

CREATE TABLE permissions (
    permission_key VARCHAR(128) PRIMARY KEY,
    description TEXT NOT NULL
);

CREATE TABLE role_permissions (
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_key VARCHAR(128) NOT NULL REFERENCES permissions(permission_key) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_key)
);

CREATE TABLE membership_roles (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    membership_id UUID NOT NULL,
    role_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (membership_id, role_id),
    CONSTRAINT membership_roles_membership_fk
        FOREIGN KEY (account_id, membership_id)
        REFERENCES account_memberships(account_id, id) ON DELETE CASCADE,
    CONSTRAINT membership_roles_role_fk
        FOREIGN KEY (account_id, role_id)
        REFERENCES roles(account_id, id) ON DELETE CASCADE
);

CREATE TABLE refresh_sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    replaced_by UUID REFERENCES refresh_sessions(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX refresh_sessions_user_active_idx
    ON refresh_sessions (user_id, expires_at DESC)
    WHERE revoked_at IS NULL;

CREATE TABLE email_verification_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX email_verification_tokens_user_idx
    ON email_verification_tokens (user_id, expires_at DESC);

INSERT INTO permissions (permission_key, description) VALUES
    ('account.read', 'View account information'),
    ('account.manage', 'Manage account settings'),
    ('users.read', 'View account members'),
    ('users.manage', 'Invite, suspend and remove account members'),
    ('roles.read', 'View roles and permissions'),
    ('roles.manage', 'Create roles and assign permissions'),
    ('servers.read', 'View connected servers'),
    ('servers.manage', 'Manage connected servers'),
    ('commands.execute', 'Execute permitted server commands'),
    ('players.read', 'View player profiles'),
    ('players.moderate', 'Apply and revoke player punishments'),
    ('logs.read', 'View server logs'),
    ('backups.read', 'View backups'),
    ('backups.manage', 'Create, delete and restore backups'),
    ('modules.manage', 'Install and configure ORVEX modules'),
    ('audit.read', 'View account audit history');

-- Every newly created account receives an Owner role with all currently defined permissions.
-- New permissions must be explicitly granted to existing owner roles by a later migration.

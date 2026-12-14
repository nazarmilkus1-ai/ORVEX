-- Dead-letter inspection and replay are separately permissioned operations.
INSERT INTO permissions (permission_key, description) VALUES
    ('dead_letter.view', 'View dead-letter event metadata for account servers'),
    ('dead_letter.replay', 'Replay dead-letter events for account servers');

-- Existing owners receive newly introduced permissions. New owners inherit the
-- complete permission catalog during account creation.
INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.permission_key
FROM roles r
CROSS JOIN permissions p
WHERE r.is_owner
  AND p.permission_key IN ('dead_letter.view', 'dead_letter.replay')
ON CONFLICT (role_id, permission_key) DO NOTHING;

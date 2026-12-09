-- Track refresh-token rotation families so reuse of an old token can revoke descendants.
ALTER TABLE refresh_sessions
    ADD COLUMN family_id UUID,
    ADD COLUMN rotated_at TIMESTAMPTZ;

WITH RECURSIVE session_families AS (
    SELECT s.id, s.id AS root_id
    FROM refresh_sessions s
    WHERE NOT EXISTS (
        SELECT 1
        FROM refresh_sessions parent
        WHERE parent.replaced_by = s.id
    )
    UNION ALL
    SELECT child.id, family.root_id
    FROM session_families family
    JOIN refresh_sessions parent ON parent.id = family.id
    JOIN refresh_sessions child ON child.id = parent.replaced_by
)
UPDATE refresh_sessions session
SET family_id = family.root_id
FROM session_families family
WHERE session.id = family.id;

UPDATE refresh_sessions
SET family_id = id
WHERE family_id IS NULL;

UPDATE refresh_sessions
SET rotated_at = revoked_at
WHERE replaced_by IS NOT NULL AND rotated_at IS NULL;

ALTER TABLE refresh_sessions
    ALTER COLUMN family_id SET DEFAULT gen_random_uuid(),
    ALTER COLUMN family_id SET NOT NULL;

CREATE INDEX refresh_sessions_family_active_idx
    ON refresh_sessions (family_id)
    WHERE revoked_at IS NULL;

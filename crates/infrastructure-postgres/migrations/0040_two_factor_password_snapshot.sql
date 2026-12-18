-- Bind pending second-factor challenges to the password state at issuance.
-- Existing pending challenges predate the snapshot and must not remain usable.
ALTER TABLE identity_2fa_challenges
    ADD COLUMN password_hash_snapshot TEXT;

UPDATE identity_2fa_challenges
SET consumed_at = COALESCE(consumed_at, NOW())
WHERE consumed_at IS NULL;

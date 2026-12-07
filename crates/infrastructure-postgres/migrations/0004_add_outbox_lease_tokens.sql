-- Requeue any in-flight leases so every post-migration claim receives a fencing token.
UPDATE outbox_events
SET locked_by = NULL,
    locked_until = NULL
WHERE locked_by IS NOT NULL OR locked_until IS NOT NULL;

ALTER TABLE outbox_events
    ADD COLUMN lock_token UUID;

ALTER TABLE outbox_events
    ADD CONSTRAINT outbox_lock_token_pair_check
    CHECK ((locked_by IS NULL) = (lock_token IS NULL));

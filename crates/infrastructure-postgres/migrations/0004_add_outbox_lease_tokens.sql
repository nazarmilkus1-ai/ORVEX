ALTER TABLE outbox_events
    ADD COLUMN lock_token UUID;

ALTER TABLE outbox_events
    ADD CONSTRAINT outbox_lock_token_pair_check
    CHECK ((locked_by IS NULL) = (lock_token IS NULL));

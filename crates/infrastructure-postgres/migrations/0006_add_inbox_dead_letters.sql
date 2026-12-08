ALTER TABLE inbox_events
    ADD COLUMN dead_lettered_at TIMESTAMPTZ;

ALTER TABLE inbox_events
    ADD CONSTRAINT inbox_events_terminal_state_check
    CHECK (NOT (processed_at IS NOT NULL AND dead_lettered_at IS NOT NULL));

CREATE INDEX inbox_events_dead_letter_idx
    ON inbox_events (consumer_name, dead_lettered_at DESC)
    WHERE dead_lettered_at IS NOT NULL;

DROP INDEX inbox_events_pending_idx;

CREATE INDEX inbox_events_pending_idx
    ON inbox_events (consumer_name, available_at, received_at, event_id)
    WHERE processed_at IS NULL AND dead_lettered_at IS NULL;

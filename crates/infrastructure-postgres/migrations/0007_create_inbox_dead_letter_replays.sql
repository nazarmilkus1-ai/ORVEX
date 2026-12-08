-- Every manual replay is recorded in the same transaction as the queue transition.
CREATE TABLE inbox_dead_letter_replays (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    consumer_name VARCHAR(128) NOT NULL,
    event_id UUID NOT NULL,
    actor_id UUID NOT NULL,
    reason VARCHAR(1000) NOT NULL,
    previous_attempts INTEGER NOT NULL CHECK (previous_attempts >= 0),
    replayed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT inbox_dead_letter_replays_event_fk
        FOREIGN KEY (consumer_name, event_id)
        REFERENCES inbox_events (consumer_name, event_id)
        ON DELETE RESTRICT,
    CONSTRAINT inbox_dead_letter_replays_reason_nonempty
        CHECK (length(btrim(reason)) > 0)
);

CREATE INDEX inbox_dead_letter_replays_event_idx
    ON inbox_dead_letter_replays (consumer_name, event_id, replayed_at DESC);

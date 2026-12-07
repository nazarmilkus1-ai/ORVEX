CREATE TABLE inbox_events (
    consumer_name VARCHAR(128) NOT NULL,
    event_id UUID NOT NULL,
    aggregate_id UUID NOT NULL,
    event_type VARCHAR(128) NOT NULL,
    payload JSONB NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    available_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    attempts INTEGER NOT NULL DEFAULT 0,
    locked_by VARCHAR(128),
    lock_token UUID,
    locked_until TIMESTAMPTZ,
    processed_at TIMESTAMPTZ,
    last_error VARCHAR(2000),

    CONSTRAINT inbox_events_consumer_name_not_blank
        CHECK (length(btrim(consumer_name)) > 0),
    CONSTRAINT inbox_events_event_type_not_blank
        CHECK (length(btrim(event_type)) > 0),
    CONSTRAINT inbox_events_attempts_non_negative
        CHECK (attempts >= 0),
    CONSTRAINT inbox_events_lock_pair_check
        CHECK ((locked_by IS NULL) = (lock_token IS NULL)),
    CONSTRAINT inbox_events_lock_expiry_pair_check
        CHECK ((locked_by IS NULL) = (locked_until IS NULL)),
    CONSTRAINT inbox_events_processed_unlocked_check
        CHECK (processed_at IS NULL OR locked_by IS NULL),
    PRIMARY KEY (consumer_name, event_id)
);

CREATE INDEX inbox_events_pending_idx
    ON inbox_events (consumer_name, available_at, received_at, event_id)
    WHERE processed_at IS NULL;

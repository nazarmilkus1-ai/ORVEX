-- Keep account security events efficient to query within the account audit stream.
CREATE INDEX account_audit_events_security_idx
    ON account_audit_events (account_id, created_at DESC, id DESC)
    WHERE target_type = 'account_security';

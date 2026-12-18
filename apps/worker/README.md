# ORVEX Worker

The worker delivers committed PostgreSQL outbox events to external consumers.

## Delivery guarantee

The outbox provides **at-least-once delivery**, not exactly-once delivery.

A delivery can reach its destination even when the worker does not receive the response. In that case the lease expires or the attempt times out, and the event is delivered again. Consumers must therefore make processing idempotent.

## Consumer contract

Every consumer must:

1. Use `OutboxMessage.id` as the stable idempotency key.
2. Persist the idempotency record and the consumer's business effect in the same transaction whenever both use the same database.
3. If the same event ID is received again, return the previously committed result without applying the effect twice.
4. Acknowledge successful delivery only after the consumer has durably accepted the event.
5. Reject or quarantine malformed and unsupported event versions without silently treating them as successful.

If the consumer's effect is in a different system that cannot share a transaction, it must use that system's idempotency mechanism or a durable local inbox/outbox workflow.

## Event identity and ordering

- `id` identifies one logical event and must remain unchanged across retries.
- `aggregate_id` identifies the aggregate that produced the event.
- `event_type` is a stable, namespaced contract name. Renaming it is a compatibility change.
- `payload` is JSON data, not executable instructions.
- Delivery order across different events is not guaranteed. Consumers that require per-aggregate ordering must enforce it explicitly using aggregate identity and an event sequence.

## Lease and timeout behavior

- A lease grants temporary ownership of one delivery attempt.
- Lease renewal uses a fencing token. A worker with an obsolete token cannot acknowledge, reschedule, or dead-letter the event.
- Inbox processing retries failures with bounded exponential delay. After the configured maximum attempts (default 10), the event enters a terminal dead-letter state and is excluded from normal claims.
- Dead-letter records retain the event payload, attempt count, timestamp, and last diagnostic for later inspection. On the PR #9 release branch, the API exposes authenticated, server-scoped endpoints to list and manually replay server dead-letter events. Listing and replay require the `dead_letter.view` and `dead_letter.replay` permissions respectively, and replay requires an audit reason. This is an explicit administrative action, not automatic retry.
- A delivery timeout means the outcome is **unknown**, not that the destination definitely did nothing.
- When a lease is lost, the worker stops waiting for that publisher future and does not acknowledge the event.
- External consumers must tolerate duplicate requests even when the worker cancels its local future.

## Security and payload rules

- Event payloads contain data only. They must never carry arbitrary shell commands, executable code, or unvalidated paths.
- Publishers validate event type and payload schema before sending.
- Credentials belong to the publisher's secret/configuration boundary. They must not be placed in event payloads or logged.
- Logs should contain event IDs and safe diagnostics, not secrets or full sensitive payloads.

## Current implementation boundary

The worker currently implements PostgreSQL claiming, lease renewal, retry scheduling, timeout handling, acknowledgement, and bounded inbox dead-lettering. The SMTP publisher delivers email verification, password reset, account invitation, new-browser sign-in alerts, and email-change confirmation/security alerts. The worker claims only these configured email event types.

New-browser alerts are created transactionally with the login session and account audit event. The email advises the user to review active sessions if they do not recognize the sign-in. Delivery requires a configured SMTP provider and a running worker.


Email changes use three event types: `identity.email_change_confirmation_requested` sends the one-time confirmation link to the new address, `identity.email_change_requested_alert` notifies the current address when a request is created, and `identity.email_changed_alert` notifies the previous address after confirmation. Tokens are never written to worker logs.

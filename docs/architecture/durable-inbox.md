# Durable inbox

## Purpose

The inbox is the receiving side of ORVEX event delivery. It records an event durably before the API reports successful acceptance. It complements the transactional outbox used by producers.

## Identity and deduplication

- The idempotency key is the pair `(consumer_name, event_id)`.
- One source event can be accepted independently by multiple named consumers.
- A repeated delivery for the same pair must not create a second inbox row or repeat the consumer's business effect.
- A duplicate key with different aggregate ID, event type, or payload is a contract violation. The receiver must reject it and emit a diagnostic instead of treating it as a harmless retry.
- Event IDs remain stable across producer retries.

## Lifecycle

1. Authenticate the producer and validate the envelope, consumer name, event type, and payload schema.
2. Insert the inbox row and commit it before returning an acceptance response.
3. A consumer worker claims pending rows with a bounded lease and a fresh fencing token.
4. Process the event idempotently. Persist the business effect and processed marker in one PostgreSQL transaction whenever they share the same database.
5. On transient failure, release the lease and schedule a retry. On success, mark the row processed.
6. Expired leases are eligible for reclamation. A stale worker cannot acknowledge or retry a row using an obsolete fencing token.

## Delivery semantics

The producer receives an acceptance response only after durable inbox insertion. This means the API has accepted responsibility for processing, not that the business operation has completed.

The overall transport remains at-least-once. Exactly-once side effects are not promised by the transport. Consumers obtain effectively-once behavior by combining a stable event ID, a durable inbox record, and a transaction that commits the business effect with the processed marker.

If a consumer's side effect targets another system, that system must support idempotency or use its own outbox/inbox workflow. A timeout leaves the remote outcome unknown.

## Data and security

- Payloads are JSON data, never executable code or shell commands.
- Consumer names and event types are bounded and validated.
- Producer authentication and authorization are separate from event deduplication.
- Secrets are not stored in payloads or logs.
- Inbox rows are retained according to a future explicit retention policy. Deleting deduplication records too early can allow an old event to be applied again.

## Current implementation boundary

Migration `0005_create_inbox_events.sql` creates the durable storage schema and pending-event index. API ingestion, duplicate-payload comparison, lease claiming, consumer processing, and end-to-end tests remain subsequent implementation tasks. The API must not report durable acceptance until the inbox insert is wired to a committed database transaction.

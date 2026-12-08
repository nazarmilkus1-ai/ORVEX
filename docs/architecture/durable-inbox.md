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

## Dead-letter inspection and replay

Dead-letter records can be listed by consumer using bounded cursor pagination. The listing returns metadata and diagnostics but deliberately omits the raw JSON payload, which may contain sensitive values.

A manual replay is an explicit state transition:
- The operator must supply an authenticated actor ID and a non-empty reason.
- The application layer must authorize the actor before invoking the infrastructure repository. The repository method itself is not an authorization boundary.
- The event row is locked in a transaction and must still be dead-lettered and unprocessed.
- The event ID and payload remain unchanged. The delivery attempt counter resets so the replay receives a fresh retry budget.
- The dead-letter state is cleared and the event becomes immediately eligible for normal claiming.
- An audit row records actor, reason, previous attempt count, event and timestamp in the same transaction. If the audit insert fails, the requeue also rolls back.
- A second replay of the same event is a no-op unless it has entered dead-letter state again after processing.

The repository primitive is internal infrastructure. It must not be exposed through an HTTP, Telegram or Discord endpoint until identity, account/server scope, fine-grained authorization and audit-aware application use cases are wired. In particular, a global consumer name is not sufficient to prove that a user owns the event's server.

## Current implementation boundary

The inbox now has durable acceptance, duplicate-payload comparison, bounded lease claiming, fencing-token acknowledgement, retry scheduling, dead-lettering, metadata-only dead-letter listing and an atomic audited replay primitive. Worker processing and PostgreSQL integration tests cover these transitions.

API ingestion, authenticated operator workflows, tenant-aware filtering, and user-facing review screens remain future tasks. The API must not report durable acceptance until the inbox insert is committed.

## Application authorization boundary

The application layer exposes separate permissions with stable keys: `dead_letter.view` and `dead_letter.replay`. Every operation first resolves the server inside the supplied account, then asks the authorization port for the actor's permission on that exact account/server pair. A server ID alone is not an ownership proof.

The list use case accepts only bounded pagination and returns metadata records without payloads. Replay requires a non-empty operator reason and a non-nil actor/event ID. The replay repository contract requires the queue transition and audit insert to commit atomically. A denied or unavailable authorization check must never reach the dead-letter repository.

The authorization and dead-letter repository ports are defined in `orvex-application`. HTTP handlers, role storage, and the concrete PostgreSQL adapter for the server-scoped repository contract are still pending. Until those adapters are connected, no user-facing replay endpoint should be exposed.

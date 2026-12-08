use orvex_infrastructure_postgres::inbox::{
    InboxError, InboxInsertResult, PostgresInboxRepository,
};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrations = "./migrations")]
async fn accepts_event_once_and_recognizes_identical_retry(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool);
    let event_id = Uuid::new_v4();
    let aggregate_id = Uuid::new_v4();
    let payload = serde_json::json!({"state": "online"});

    assert_eq!(
        repository
            .accept(
                "audit",
                event_id,
                aggregate_id,
                "server.state.changed",
                payload.clone(),
            )
            .await
            .expect("first delivery is durable"),
        InboxInsertResult::Inserted
    );
    assert_eq!(
        repository
            .accept(
                "audit",
                event_id,
                aggregate_id,
                "server.state.changed",
                payload,
            )
            .await
            .expect("identical retry is deduplicated"),
        InboxInsertResult::Duplicate
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_reused_event_id_with_different_payload(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool);
    let event_id = Uuid::new_v4();
    let aggregate_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            aggregate_id,
            "server.state.changed",
            serde_json::json!({"state": "online"}),
        )
        .await
        .expect("first event accepted");

    let result = repository
        .accept(
            "audit",
            event_id,
            aggregate_id,
            "server.state.changed",
            serde_json::json!({"state": "offline"}),
        )
        .await;

    assert!(matches!(result, Err(InboxError::IdempotencyConflict)));
}

#[sqlx::test(migrations = "./migrations")]
async fn claims_are_scoped_and_stale_fencing_token_cannot_process(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool);
    let event_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            Uuid::new_v4(),
            "server.started",
            serde_json::json!({"name": "test"}),
        )
        .await
        .expect("event accepted");

    let first = repository
        .claim("audit", "worker-a", 10, 60)
        .await
        .expect("first claim");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].attempts, 1);
    assert_eq!(
        repository
            .claim("audit", "worker-b", 10, 60)
            .await
            .expect("second worker sees no leased event")
            .len(),
        0
    );

    let first_token = first[0].lock_token.expect("claim has fencing token");
    assert!(
        repository
            .retry("audit", event_id, first_token, 0, "temporary failure")
            .await
            .expect("retry releases lease")
    );

    let second = repository
        .claim("audit", "worker-b", 10, 60)
        .await
        .expect("reclaim");
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].attempts, 2);
    let second_token = second[0].lock_token.expect("reclaim has new token");
    assert_ne!(first_token, second_token);

    assert!(
        !repository
            .mark_processed("audit", event_id, first_token)
            .await
            .expect("stale token is rejected")
    );
    assert!(
        repository
            .mark_processed("audit", event_id, second_token)
            .await
            .expect("current lease owner processes event")
    );
    assert_eq!(
        repository
            .claim("audit", "worker-c", 10, 60)
            .await
            .expect("processed event is not claimable")
            .len(),
        0
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_lease_is_reclaimed_and_old_fencing_token_is_rejected(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            Uuid::new_v4(),
            "server.started",
            serde_json::json!({"name": "lease-expiry"}),
        )
        .await
        .expect("event accepted");

    let first_claim = repository
        .claim("audit", "worker-a", 1, 60)
        .await
        .expect("first worker claims event");
    assert_eq!(first_claim.len(), 1);
    assert_eq!(first_claim[0].attempts, 1);
    let old_token = first_claim[0].lock_token.expect("first claim has token");

    sqlx::query(
        "UPDATE inbox_events SET locked_until = NOW() - INTERVAL '1 second'
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("audit")
    .bind(event_id)
    .execute(&pool)
    .await
    .expect("test expires the first lease");

    let second_claim = repository
        .claim("audit", "worker-b", 1, 60)
        .await
        .expect("second worker reclaims expired event");
    assert_eq!(second_claim.len(), 1);
    assert_eq!(second_claim[0].attempts, 2);
    let new_token = second_claim[0].lock_token.expect("reclaim has new token");
    assert_ne!(old_token, new_token);

    assert!(
        !repository
            .mark_processed("audit", event_id, old_token)
            .await
            .expect("expired fencing token is rejected")
    );
    assert!(
        repository
            .mark_processed("audit", event_id, new_token)
            .await
            .expect("current lease owner processes event")
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn same_event_can_be_delivered_to_independent_consumers(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool);
    let event_id = Uuid::new_v4();
    let aggregate_id = Uuid::new_v4();
    let payload = serde_json::json!({"kind": "server.started"});

    repository
        .accept(
            "audit",
            event_id,
            aggregate_id,
            "server.started",
            payload.clone(),
        )
        .await
        .expect("audit accepts event");
    repository
        .accept(
            "notifications",
            event_id,
            aggregate_id,
            "server.started",
            payload,
        )
        .await
        .expect("notifications accepts same event independently");

    assert_eq!(
        repository
            .claim("audit", "worker-a", 1, 30)
            .await
            .expect("audit claim")
            .len(),
        1
    );
    assert_eq!(
        repository
            .claim("notifications", "worker-b", 1, 30)
            .await
            .expect("notifications claim")
            .len(),
        1
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn dead_lettered_event_is_terminal_and_not_claimable(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            Uuid::new_v4(),
            "server.invalid",
            serde_json::json!({"invalid": true}),
        )
        .await
        .expect("event accepted");

    let claimed = repository
        .claim("audit", "worker-a", 1, 30)
        .await
        .expect("worker claims event");
    assert_eq!(claimed.len(), 1);
    let token = claimed[0].lock_token.expect("claim has fencing token");

    assert!(
        repository
            .dead_letter("audit", event_id, token, "unsupported event schema")
            .await
            .expect("current lease owner can dead-letter event")
    );

    let row = sqlx::query_as::<
        _,
        (
            Option<chrono::DateTime<chrono::Utc>>,
            Option<String>,
            Option<String>,
        ),
    >(
        "SELECT dead_lettered_at, last_error, locked_by
         FROM inbox_events WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("audit")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("dead-letter record remains inspectable");

    assert!(row.0.is_some());
    assert_eq!(row.1.as_deref(), Some("unsupported event schema"));
    assert!(row.2.is_none());

    assert_eq!(
        repository
            .claim("audit", "worker-b", 1, 30)
            .await
            .expect("dead-lettered event must not be claimable"),
        Vec::new()
    );
}


#[sqlx::test(migrations = "./migrations")]
async fn dead_letter_can_be_inspected_and_replayed_with_atomic_audit(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = Uuid::new_v4();
    let aggregate_id = Uuid::new_v4();
    let actor_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            aggregate_id,
            "server.started",
            serde_json::json!({"name": "replay-test"}),
        )
        .await
        .expect("event accepted");

    let claimed = repository
        .claim("audit", "worker-a", 1, 30)
        .await
        .expect("worker claims event");
    let token = claimed[0].lock_token.expect("claim has fencing token");
    assert!(
        repository
            .dead_letter("audit", event_id, token, "temporary downstream failure")
            .await
            .expect("event dead-lettered")
    );

    let listed = repository
        .list_dead_letters("audit", 10, None)
        .await
        .expect("dead letters listed");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].event_id, event_id);
    assert_eq!(listed[0].aggregate_id, aggregate_id);
    assert_eq!(listed[0].attempts, 1);
    assert_eq!(
        listed[0].last_error.as_deref(),
        Some("temporary downstream failure")
    );

    assert!(
        repository
            .replay_dead_letter("audit", event_id, actor_id, "Reviewed and approved")
            .await
            .expect("dead letter replayed")
    );
    assert!(
        !repository
            .replay_dead_letter("audit", event_id, actor_id, "Duplicate replay")
            .await
            .expect("second replay is a no-op")
    );

    let pending = repository
        .claim("audit", "worker-b", 1, 30)
        .await
        .expect("replayed event is claimable");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].event_id, event_id);
    assert_eq!(pending[0].attempts, 1);

    let audit = sqlx::query_as::<_, (Uuid, String, i32)>(
        "SELECT actor_id, reason, previous_attempts
         FROM inbox_dead_letter_replays
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("audit")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("replay audit is committed");
    assert_eq!(audit.0, actor_id);
    assert_eq!(audit.1, "Reviewed and approved");
    assert_eq!(audit.2, 1);

    assert!(
        repository
            .list_dead_letters("audit", 10, None)
            .await
            .expect("replayed event is no longer dead-lettered")
            .is_empty()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn replay_rejects_invalid_reason_and_non_dead_letter_event(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool);
    let event_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            Uuid::new_v4(),
            "server.started",
            serde_json::json!({"name": "not-dead-lettered"}),
        )
        .await
        .expect("event accepted");

    assert!(matches!(
        repository
            .replay_dead_letter("audit", event_id, Uuid::new_v4(), " ")
            .await,
        Err(InboxError::InvalidInput)
    ));
    assert!(
        !repository
            .replay_dead_letter("audit", event_id, Uuid::new_v4(), "manual review")
            .await
            .expect("non-dead-letter event is not replayable")
    );
}

use orvex_infrastructure_postgres::inbox::{
    InboxError, InboxInsertResult, PostgresInboxRepository,
};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrations = "../migrations")]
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

#[sqlx::test(migrations = "../migrations")]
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

#[sqlx::test(migrations = "../migrations")]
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

#[sqlx::test(migrations = "../migrations")]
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

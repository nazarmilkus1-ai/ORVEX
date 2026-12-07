use async_trait::async_trait;
use orvex_infrastructure_postgres::{OutboxMessage, PostgresServerRepository};
use orvex_worker::{EventPublisher, OutboxWorker, PublishError};
use sqlx::PgPool;
use uuid::Uuid;

struct TestPublisher {
    should_fail: bool,
}

#[async_trait]
impl EventPublisher for TestPublisher {
    async fn publish(&self, _event: &OutboxMessage) -> Result<(), PublishError> {
        if self.should_fail {
            Err(PublishError::new("simulated delivery failure"))
        } else {
            Ok(())
        }
    }
}

async fn enqueue_event(repository: &PostgresServerRepository) -> Uuid {
    let event_id = Uuid::new_v4();
    repository
        .enqueue_outbox_event(
            event_id,
            Uuid::new_v4(),
            "test.event",
            serde_json::json!({"value": 42}),
        )
        .await
        .expect("event should be inserted");
    event_id
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn worker_acknowledges_successful_delivery(pool: PgPool) {
    let repository = PostgresServerRepository::new(pool.clone());
    let event_id = enqueue_event(&repository).await;
    let worker = OutboxWorker::new(
        repository,
        TestPublisher { should_fail: false },
        "integration-worker".to_owned(),
        5,
        30,
    )
    .expect("worker configuration should be valid");

    let report = worker.process_batch().await.expect("batch should process");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.published, 1);
    assert_eq!(report.retried, 0);
    assert_eq!(report.lease_lost, 0);

    let published_at = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT published_at FROM outbox_events WHERE id = $1",
    )
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("event should remain in outbox");
    assert!(published_at.is_some());
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn worker_releases_failed_delivery_for_retry(pool: PgPool) {
    let repository = PostgresServerRepository::new(pool.clone());
    let event_id = enqueue_event(&repository).await;
    let worker = OutboxWorker::new(
        repository,
        TestPublisher { should_fail: true },
        "integration-worker".to_owned(),
        5,
        30,
    )
    .expect("worker configuration should be valid");

    let report = worker.process_batch().await.expect("batch should process");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.published, 0);
    assert_eq!(report.retried, 1);
    assert_eq!(report.lease_lost, 0);

    let row = sqlx::query_as::<_, (Option<String>, Option<String>, Option<chrono::DateTime<chrono::Utc>>)>(
        "SELECT locked_by, last_error, published_at FROM outbox_events WHERE id = $1",
    )
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("event should remain in outbox");

    assert!(row.0.is_none(), "failed event lease should be released");
    assert_eq!(row.1.as_deref(), Some("simulated delivery failure"));
    assert!(row.2.is_none(), "failed event must not be marked published");
}

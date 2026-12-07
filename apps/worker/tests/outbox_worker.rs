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

    let row = sqlx::query_as::<
        _,
        (
            Option<String>,
            Option<String>,
            Option<chrono::DateTime<chrono::Utc>>,
        ),
    >("SELECT locked_by, last_error, published_at FROM outbox_events WHERE id = $1")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("event should remain in outbox");

    assert!(row.0.is_none(), "failed event lease should be released");
    assert_eq!(row.1.as_deref(), Some("simulated delivery failure"));
    assert!(row.2.is_none(), "failed event must not be marked published");
}

struct BlockingPublisher {
    started: std::sync::Arc<tokio::sync::Notify>,
}

#[async_trait]
impl EventPublisher for BlockingPublisher {
    async fn publish(&self, _event: &OutboxMessage) -> Result<(), PublishError> {
        self.started.notify_one();
        std::future::pending::<()>().await;
        Ok(())
    }
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn worker_stops_publishing_after_lease_is_reclaimed(pool: PgPool) {
    let repository = PostgresServerRepository::new(pool.clone());
    let event_id = enqueue_event(&repository).await;
    let started = std::sync::Arc::new(tokio::sync::Notify::new());
    let worker = OutboxWorker::new(
        repository.clone(),
        BlockingPublisher {
            started: started.clone(),
        },
        "original-worker".to_owned(),
        1,
        6,
    )
    .expect("worker configuration should be valid");

    let worker_task = tokio::spawn(async move { worker.process_batch().await });
    started.notified().await;

    sqlx::query(
        "UPDATE outbox_events SET locked_until = NOW() - INTERVAL '1 second' WHERE id = $1",
    )
    .bind(event_id)
    .execute(&pool)
    .await
    .expect("test should expire the original lease");

    let replacement_claim = repository
        .claim_outbox_events("replacement-worker", 1, 30)
        .await
        .expect("replacement worker should reclaim expired event");
    assert_eq!(replacement_claim.len(), 1);

    let report = tokio::time::timeout(std::time::Duration::from_secs(4), worker_task)
        .await
        .expect("worker should detect lost lease")
        .expect("worker task should not panic")
        .expect("batch should finish after lease loss");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.published, 0);
    assert_eq!(report.lease_lost, 1);

    let published_at = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT published_at FROM outbox_events WHERE id = $1",
    )
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("event should remain in outbox");
    assert!(published_at.is_none());
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn worker_schedules_retry_when_delivery_times_out(pool: PgPool) {
    let repository = PostgresServerRepository::new(pool.clone());
    let event_id = enqueue_event(&repository).await;
    let started = std::sync::Arc::new(tokio::sync::Notify::new());
    let worker = OutboxWorker::new(
        repository,
        BlockingPublisher {
            started: started.clone(),
        },
        "timeout-worker".to_owned(),
        1,
        30,
    )
    .expect("worker configuration should be valid")
    .with_delivery_timeout(std::time::Duration::from_millis(50))
    .expect("test timeout should be valid");

    let report = worker.process_batch().await.expect("batch should process");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.published, 0);
    assert_eq!(report.retried, 1);
    assert_eq!(report.lease_lost, 0);

    let last_error = sqlx::query_scalar::<_, Option<String>>(
        "SELECT last_error FROM outbox_events WHERE id = $1",
    )
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("timeout diagnostic should be stored");
    assert_eq!(
        last_error.as_deref(),
        Some("delivery exceeded its configured timeout")
    );
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn replacement_worker_recovers_event_after_previous_worker_stops(pool: PgPool) {
    let repository = PostgresServerRepository::new(pool.clone());
    let event_id = enqueue_event(&repository).await;

    let abandoned_claim = repository
        .claim_outbox_events("crashed-worker", 1, 30)
        .await
        .expect("first worker should claim event");
    assert_eq!(abandoned_claim.len(), 1);

    sqlx::query(
        "UPDATE outbox_events SET locked_until = NOW() - INTERVAL '1 second' WHERE id = $1",
    )
    .bind(event_id)
    .execute(&pool)
    .await
    .expect("test should expire abandoned lease");

    let worker = OutboxWorker::new(
        repository,
        TestPublisher { should_fail: false },
        "replacement-worker".to_owned(),
        1,
        30,
    )
    .expect("replacement worker configuration should be valid");

    let report = worker
        .process_batch()
        .await
        .expect("replacement should process event");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.published, 1);
    assert_eq!(report.retried, 0);
    assert_eq!(report.lease_lost, 0);

    let row = sqlx::query_as::<_, (i32, Option<chrono::DateTime<chrono::Utc>>)>(
        "SELECT attempts, published_at FROM outbox_events WHERE id = $1",
    )
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("recovered event should remain inspectable");
    assert_eq!(row.0, 2);
    assert!(row.1.is_some());
}

use async_trait::async_trait;
use orvex_application::{EventConsumer, EventHandlingError, IncomingEvent};
use orvex_infrastructure_postgres::inbox::{InboxInsertResult, PostgresInboxRepository};
use orvex_worker::inbox::InboxDispatcher;
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::sync::Notify;
use uuid::Uuid;

#[derive(Clone, Copy)]
enum HandlerBehavior {
    Succeed,
    Fail,
    Block,
}

struct TestConsumer {
    behavior: HandlerBehavior,
    calls: AtomicUsize,
    started: Option<Arc<Notify>>,
    release: Option<Arc<Notify>>,
}

impl TestConsumer {
    fn new(behavior: HandlerBehavior) -> Self {
        Self {
            behavior,
            calls: AtomicUsize::new(0),
            started: None,
            release: None,
        }
    }

    fn blocking(started: Arc<Notify>, release: Arc<Notify>) -> Self {
        Self {
            behavior: HandlerBehavior::Block,
            calls: AtomicUsize::new(0),
            started: Some(started),
            release: Some(release),
        }
    }
}

#[async_trait]
impl EventConsumer for TestConsumer {
    async fn handle(&self, _event: &IncomingEvent) -> Result<(), EventHandlingError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(started) = &self.started {
            started.notify_one();
        }

        match self.behavior {
            HandlerBehavior::Succeed => Ok(()),
            HandlerBehavior::Fail => {
                Err(EventHandlingError::retryable("simulated consumer failure"))
            }
            HandlerBehavior::Block => {
                if let Some(release) = &self.release {
                    release.notified().await;
                }
                Ok(())
            }
        }
    }
}

async fn accept_event(repository: &PostgresInboxRepository, event_type: &str) -> Uuid {
    let event_id = Uuid::new_v4();
    let result = repository
        .accept(
            "integration-consumer",
            event_id,
            Uuid::new_v4(),
            event_type,
            serde_json::json!({"value": 42}),
        )
        .await
        .expect("event should be accepted");

    assert_eq!(result, InboxInsertResult::Inserted);
    event_id
}

fn dispatcher(
    repository: PostgresInboxRepository,
    handler: Arc<dyn EventConsumer>,
    worker_id: &str,
    lease_seconds: i64,
) -> InboxDispatcher {
    let mut handlers = HashMap::new();
    handlers.insert("test.event.v1".to_owned(), handler);

    InboxDispatcher::new(
        repository,
        "integration-consumer".to_owned(),
        worker_id.to_owned(),
        handlers,
        1,
        lease_seconds,
    )
    .expect("dispatcher configuration should be valid")
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_acknowledges_successful_event(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "test.event.v1").await;
    let handler = Arc::new(TestConsumer::new(HandlerBehavior::Succeed));
    let dispatcher = dispatcher(repository, handler.clone(), "success-worker", 30);

    let report = dispatcher
        .process_batch()
        .await
        .expect("event batch should process");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.processed, 1);
    assert_eq!(report.retried, 0);
    assert_eq!(report.lease_lost, 0);
    assert_eq!(handler.calls.load(Ordering::SeqCst), 1);

    let processed_at = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT processed_at FROM inbox_events
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("integration-consumer")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("processed event should remain inspectable");
    assert!(processed_at.is_some());
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_releases_failed_event_for_retry(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "test.event.v1").await;
    let handler = Arc::new(TestConsumer::new(HandlerBehavior::Fail));
    let dispatcher = dispatcher(repository, handler.clone(), "failure-worker", 30);

    let report = dispatcher
        .process_batch()
        .await
        .expect("failed event should be scheduled for retry");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.processed, 0);
    assert_eq!(report.retried, 1);
    assert_eq!(report.lease_lost, 0);
    assert_eq!(handler.calls.load(Ordering::SeqCst), 1);

    let row = sqlx::query_as::<
        _,
        (
            Option<String>,
            Option<String>,
            Option<chrono::DateTime<chrono::Utc>>,
        ),
    >(
        "SELECT locked_by, last_error, processed_at FROM inbox_events
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("integration-consumer")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("failed event should remain inspectable");

    assert!(row.0.is_none(), "failed event lease should be released");
    assert_eq!(row.1.as_deref(), Some("simulated consumer failure"));
    assert!(row.2.is_none(), "failed event must not be marked processed");
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_retries_event_without_registered_handler(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "unknown.event.v1").await;
    let handler = Arc::new(TestConsumer::new(HandlerBehavior::Succeed));
    let dispatcher = dispatcher(repository, handler.clone(), "unhandled-worker", 30);

    let report = dispatcher
        .process_batch()
        .await
        .expect("unhandled event should be scheduled for retry");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.unhandled, 1);
    assert_eq!(report.retried, 1);
    assert_eq!(report.processed, 0);
    assert_eq!(handler.calls.load(Ordering::SeqCst), 0);

    let row = sqlx::query_as::<_, (Option<String>, Option<String>)>(
        "SELECT locked_by, last_error FROM inbox_events
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("integration-consumer")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("unhandled event should remain inspectable");

    assert!(row.0.is_none(), "unhandled event lease should be released");
    assert_eq!(
        row.1.as_deref(),
        Some("no handler registered for event type")
    );
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_stops_handling_after_lease_is_reclaimed(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "test.event.v1").await;
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let handler = Arc::new(TestConsumer::blocking(started.clone(), release));
    let dispatcher = dispatcher(repository.clone(), handler, "original-worker", 6);

    let worker_task = tokio::spawn(async move { dispatcher.process_batch().await });
    started.notified().await;

    sqlx::query(
        "UPDATE inbox_events
         SET locked_until = NOW() - INTERVAL '1 second'
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("integration-consumer")
    .bind(event_id)
    .execute(&pool)
    .await
    .expect("test should expire the original lease");

    let replacement_claim = repository
        .claim("integration-consumer", "replacement-worker", 1, 30)
        .await
        .expect("replacement worker should reclaim expired event");
    assert_eq!(replacement_claim.len(), 1);

    let report = tokio::time::timeout(std::time::Duration::from_secs(4), worker_task)
        .await
        .expect("dispatcher should detect lost lease")
        .expect("dispatcher task should not panic")
        .expect("batch should finish after lease loss");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.processed, 0);
    assert_eq!(report.lease_lost, 1);
    assert_eq!(report.retried, 0);
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_schedules_retry_when_handler_times_out(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "test.event.v1").await;
    let handler = Arc::new(TestConsumer::blocking(
        Arc::new(Notify::new()),
        Arc::new(Notify::new()),
    ));
    let dispatcher = dispatcher(repository, handler.clone(), "timeout-worker", 30)
        .with_processing_timeout(std::time::Duration::from_millis(50))
        .expect("short processing timeout should be valid");

    let report = dispatcher
        .process_batch()
        .await
        .expect("timed out event should be scheduled for retry");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.processed, 0);
    assert_eq!(report.retried, 1);
    assert_eq!(report.lease_lost, 0);
    assert_eq!(handler.calls.load(Ordering::SeqCst), 1);

    let row = sqlx::query_as::<
        _,
        (
            Option<String>,
            Option<String>,
            Option<chrono::DateTime<chrono::Utc>>,
        ),
    >(
        "SELECT locked_by, last_error, processed_at FROM inbox_events
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("integration-consumer")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("timed out event should remain inspectable");

    assert!(row.0.is_none(), "timed out event lease should be released");
    assert_eq!(
        row.1.as_deref(),
        Some("event handling exceeded its configured timeout")
    );
    assert!(
        row.2.is_none(),
        "timed out event must not be marked processed"
    );
}

#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_renews_lease_during_long_running_handler(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "test.event.v1").await;
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let handler = Arc::new(TestConsumer::blocking(started.clone(), release.clone()));
    let dispatcher = dispatcher(repository, handler, "renewal-worker", 6);

    let worker_task = tokio::spawn(async move { dispatcher.process_batch().await });
    started.notified().await;

    tokio::time::sleep(std::time::Duration::from_millis(2300)).await;

    let locked_until = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT locked_until FROM inbox_events
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("integration-consumer")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("active lease should remain inspectable");

    let locked_until = locked_until.expect("handler should still own a lease");
    let remaining = locked_until - chrono::Utc::now();
    assert!(
        remaining.num_seconds() >= 4,
        "lease should have been renewed, remaining seconds: {}",
        remaining.num_seconds()
    );

    release.notify_one();

    let report = tokio::time::timeout(std::time::Duration::from_secs(3), worker_task)
        .await
        .expect("released handler should finish")
        .expect("dispatcher task should not panic")
        .expect("batch should complete");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.processed, 1);
    assert_eq!(report.lease_lost, 0);
}


#[sqlx::test(migrations = "../../crates/infrastructure-postgres/migrations")]
async fn dispatcher_dead_letters_event_after_maximum_attempts(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = accept_event(&repository, "test.event.v1").await;
    let handler = Arc::new(TestConsumer::new(HandlerBehavior::Fail));
    let dispatcher = dispatcher(repository, handler.clone(), "dead-letter-worker", 30)
        .with_max_attempts(1)
        .expect("one attempt should be a valid limit");

    let report = dispatcher
        .process_batch()
        .await
        .expect("exhausted event should be dead-lettered");

    assert_eq!(report.claimed, 1);
    assert_eq!(report.processed, 0);
    assert_eq!(report.retried, 0);
    assert_eq!(report.dead_lettered, 1);
    assert_eq!(report.lease_lost, 0);
    assert_eq!(handler.calls.load(Ordering::SeqCst), 1);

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
    .bind("integration-consumer")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("dead-lettered event should remain inspectable");

    assert!(row.0.is_some());
    assert_eq!(row.1.as_deref(), Some("simulated consumer failure"));
    assert!(row.2.is_none());
}

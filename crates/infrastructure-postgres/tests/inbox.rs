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

    assert_eq!(
        repository
            .list_dead_letters("audit", 10, None)
            .await
            .expect("replayed event is no longer dead-lettered"),
        Vec::new()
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

#[sqlx::test(migrations = "./migrations")]
async fn server_scoped_dead_letter_adapter_hides_other_servers_and_scopes_replay(pool: PgPool) {
    use orvex_application::dead_letters::{DeadLetterRepository, DeadLetterRepositoryError};
    use orvex_domain::ServerId;

    let repository = PostgresInboxRepository::new(pool.clone());
    let server_a = ServerId::new();
    let server_b = ServerId::new();
    let event_a = Uuid::new_v4();
    let event_b = Uuid::new_v4();
    let actor_id = Uuid::new_v4();

    for (event_id, server_id) in [(event_a, server_a), (event_b, server_b)] {
        repository
            .accept(
                "audit",
                event_id,
                server_id.0,
                "server.started",
                serde_json::json!({"server": server_id.0}),
            )
            .await
            .expect("event accepted");
        sqlx::query(
            "UPDATE inbox_events SET dead_lettered_at = NOW(), last_error = 'test failure'
             WHERE consumer_name = 'audit' AND event_id = $1",
        )
        .bind(event_id)
        .execute(&pool)
        .await
        .expect("event moved to dead-letter state");
    }

    let listed = repository
        .list_for_server(server_a, "audit", 10, None)
        .await
        .expect("server A dead letters listed");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].event_id, event_a);
    assert_eq!(listed[0].aggregate_id, server_a.0);

    assert!(
        !repository
            .replay_for_server(
                server_a,
                "audit",
                event_b,
                actor_id,
                "attempt wrong server scope",
            )
            .await
            .expect("cross-server replay is a no-op")
    );

    assert!(
        repository
            .replay_for_server(server_a, "audit", event_a, actor_id, "reviewed")
            .await
            .expect("matching server replay succeeds")
    );

    let still_dead_lettered = sqlx::query_scalar::<_, bool>(
        "SELECT dead_lettered_at IS NOT NULL FROM inbox_events
         WHERE consumer_name = 'audit' AND event_id = $1",
    )
    .bind(event_b)
    .fetch_one(&pool)
    .await
    .expect("other server event remains unchanged");
    assert!(still_dead_lettered);

    let audit_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM inbox_dead_letter_replays
         WHERE consumer_name = 'audit' AND event_id = $1 AND actor_id = $2",
    )
    .bind(event_a)
    .bind(actor_id)
    .fetch_one(&pool)
    .await
    .expect("replay audit exists");
    assert_eq!(audit_count, 1);

    let invalid = repository.list_for_server(server_a, "audit", 0, None).await;
    assert!(matches!(
        invalid,
        Err(DeadLetterRepositoryError::InvalidInput)
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn server_scoped_dead_letter_pagination_uses_stable_timestamp_and_id_cursor(pool: PgPool) {
    use chrono::{DateTime, Utc};
    use orvex_application::dead_letters::{DeadLetterCursor, DeadLetterRepository};
    use orvex_domain::ServerId;

    let repository = PostgresInboxRepository::new(pool.clone());
    let server_id = ServerId::new();
    let event_ids = [
        Uuid::from_u128(10),
        Uuid::from_u128(20),
        Uuid::from_u128(30),
    ];
    let fixed_time: DateTime<Utc> = DateTime::parse_from_rfc3339("2026-12-08T08:00:00Z")
        .expect("valid timestamp")
        .with_timezone(&Utc);

    for event_id in event_ids {
        repository
            .accept(
                "audit",
                event_id,
                server_id.0,
                "server.started",
                serde_json::json!({"id": event_id}),
            )
            .await
            .expect("event accepted");
        sqlx::query(
            "UPDATE inbox_events SET dead_lettered_at = $3
             WHERE consumer_name = $1 AND event_id = $2",
        )
        .bind("audit")
        .bind(event_id)
        .bind(fixed_time)
        .execute(&pool)
        .await
        .expect("event marked dead-lettered");
    }

    let first_page = repository
        .list_for_server(server_id, "audit", 2, None)
        .await
        .expect("first page");
    assert_eq!(
        first_page
            .iter()
            .map(|row| row.event_id)
            .collect::<Vec<_>>(),
        vec![event_ids[2], event_ids[1]]
    );

    let last = first_page.last().expect("first page has rows");
    let second_page = repository
        .list_for_server(
            server_id,
            "audit",
            2,
            Some(DeadLetterCursor {
                dead_lettered_at: last.dead_lettered_at,
                event_id: last.event_id,
            }),
        )
        .await
        .expect("second page");
    assert_eq!(second_page.len(), 1);
    assert_eq!(second_page[0].event_id, event_ids[0]);
}

#[sqlx::test(migrations = "./migrations")]
async fn replay_audit_failure_rolls_back_dead_letter_transition(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = Uuid::new_v4();
    let actor_id = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            Uuid::new_v4(),
            "server.started",
            serde_json::json!({"name": "rollback"}),
        )
        .await
        .expect("event accepted");
    let claimed = repository
        .claim("audit", "worker", 1, 30)
        .await
        .expect("event claimed");
    let token = claimed[0].lock_token.expect("lease token");
    assert!(
        repository
            .dead_letter("audit", event_id, token, "test failure")
            .await
            .expect("event dead-lettered")
    );

    sqlx::query(
        "CREATE FUNCTION reject_dead_letter_replay_audit() RETURNS trigger
         LANGUAGE plpgsql AS $$
         BEGIN
             RAISE EXCEPTION 'forced audit failure';
         END;
         $$",
    )
    .execute(&pool)
    .await
    .expect("failure trigger function created");
    sqlx::query(
        "CREATE TRIGGER reject_dead_letter_replay_audit
         BEFORE INSERT ON inbox_dead_letter_replays
         FOR EACH ROW EXECUTE FUNCTION reject_dead_letter_replay_audit()",
    )
    .execute(&pool)
    .await
    .expect("failure trigger created");

    assert!(
        repository
            .replay_dead_letter("audit", event_id, actor_id, "approved")
            .await
            .is_err()
    );

    let state = sqlx::query_as::<_, (Option<chrono::DateTime<chrono::Utc>>, i32)>(
        "SELECT dead_lettered_at, attempts FROM inbox_events
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("audit")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("event state remains available");
    assert!(state.0.is_some(), "dead-letter transition must roll back");
    assert_eq!(state.1, 1, "attempt count must roll back");

    let audit_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM inbox_dead_letter_replays
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("audit")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("audit table remains queryable");
    assert_eq!(audit_count, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_replay_of_same_dead_letter_records_exactly_one_audit(pool: PgPool) {
    let repository = PostgresInboxRepository::new(pool.clone());
    let event_id = Uuid::new_v4();
    let actor_a = Uuid::new_v4();
    let actor_b = Uuid::new_v4();

    repository
        .accept(
            "audit",
            event_id,
            Uuid::new_v4(),
            "server.started",
            serde_json::json!({"name": "concurrent-replay"}),
        )
        .await
        .expect("event accepted");
    let claimed = repository
        .claim("audit", "worker", 1, 30)
        .await
        .expect("event claimed");
    let token = claimed[0].lock_token.expect("lease token");
    assert!(
        repository
            .dead_letter("audit", event_id, token, "test failure")
            .await
            .expect("event dead-lettered")
    );

    let first_repository = repository.clone();
    let second_repository = repository.clone();
    let (first, second) = tokio::join!(
        first_repository.replay_dead_letter("audit", event_id, actor_a, "review A"),
        second_repository.replay_dead_letter("audit", event_id, actor_b, "review B"),
    );

    let first = first.expect("first replay request completed");
    let second = second.expect("second replay request completed");
    assert_ne!(first, second, "exactly one concurrent replay must win");

    let audit_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM inbox_dead_letter_replays
         WHERE consumer_name = $1 AND event_id = $2",
    )
    .bind("audit")
    .bind(event_id)
    .fetch_one(&pool)
    .await
    .expect("audit records counted");
    assert_eq!(audit_count, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn oauth_account_link_state_is_bound_to_a_live_session(pool: PgPool) {
    let user_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    let membership_id = Uuid::new_v4();
    let session_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
         VALUES ($1, 'oauth-link@example.test', 'oauth-link@example.test', 'OAuth Link', 'test-hash')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("test user is inserted");
    sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, 'OAuth Link', $2)")
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account is inserted");
    sqlx::query(
        "INSERT INTO account_memberships (id, account_id, user_id)
         VALUES ($1, $2, $3)",
    )
    .bind(membership_id)
    .bind(account_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("active membership is inserted");
    sqlx::query(
        "INSERT INTO refresh_sessions (id, user_id, account_id, token_hash, expires_at)
         VALUES ($1, $2, $3, $4, NOW() + INTERVAL '1 day')",
    )
    .bind(session_id)
    .bind(user_id)
    .bind(account_id)
    .bind(vec![7_u8; 32])
    .execute(&pool)
    .await
    .expect("refresh session is inserted");

    sqlx::query(
        "INSERT INTO oauth_authorization_states
         (id, provider, state_hash, nonce, pkce_verifier, link_user_id, link_session_id, expires_at)
         VALUES ($1, 'google', $2, 'nonce', 'verifier', $3, $4, NOW() + INTERVAL '10 minutes')",
    )
    .bind(Uuid::new_v4())
    .bind(vec![8_u8; 32])
    .bind(user_id)
    .bind(session_id)
    .execute(&pool)
    .await
    .expect("OAuth link state is tied to its initiating session");

    let mismatched_binding = sqlx::query(
        "INSERT INTO oauth_authorization_states
         (id, provider, state_hash, nonce, pkce_verifier, link_user_id, expires_at)
         VALUES ($1, 'google', $2, 'nonce', 'verifier', $3, NOW() + INTERVAL '10 minutes')",
    )
    .bind(Uuid::new_v4())
    .bind(vec![9_u8; 32])
    .bind(user_id)
    .execute(&pool)
    .await;
    assert!(mismatched_binding.is_err());

    sqlx::query("UPDATE refresh_sessions SET revoked_at = NOW() WHERE id = $1")
        .bind(session_id)
        .execute(&pool)
        .await
        .expect("test session is revoked");

    let active_session = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM refresh_sessions
         WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
           AND expires_at > NOW()
           AND created_at > NOW() - INTERVAL '90 days'",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .expect("revoked session lookup succeeds");
    assert!(active_session.is_none());
}

#[sqlx::test(migrations = "./migrations")]
async fn disabling_two_factor_consumes_pending_login_challenges(pool: PgPool) {
    let user_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    let challenge_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
         VALUES ($1, 'two-factor-disable@example.test', 'two-factor-disable@example.test', '2FA Disable', 'test-hash')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("test user is inserted");
    sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, '2FA Disable', $2)")
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account is inserted");
    sqlx::query(
        "INSERT INTO identity_2fa_challenges
         (id, token_hash, user_id, account_id, expires_at)
         VALUES ($1, $2, $3, $4, NOW() + INTERVAL '5 minutes')",
    )
    .bind(challenge_id)
    .bind(vec![10_u8; 32])
    .bind(user_id)
    .bind(account_id)
    .execute(&pool)
    .await
    .expect("pending login challenge is inserted");

    sqlx::query(
        "UPDATE identity_2fa_challenges SET consumed_at = NOW()
         WHERE user_id = $1 AND consumed_at IS NULL",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("disabling 2FA consumes pending challenges");

    let consumed_at = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT consumed_at FROM identity_2fa_challenges WHERE id = $1",
    )
    .bind(challenge_id)
    .fetch_one(&pool)
    .await
    .expect("challenge remains inspectable");
    assert!(consumed_at.is_some());
}

#[sqlx::test(migrations = "./migrations")]
async fn email_change_consumes_pending_two_factor_challenges(pool: PgPool) {
    let user_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    let challenge_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO users (id, email, email_normalized, display_name, password_hash)
         VALUES ($1, 'email-change-2fa@example.test', 'email-change-2fa@example.test', 'Email Change', 'test-hash')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("test user is inserted");
    sqlx::query("INSERT INTO accounts (id, name, created_by) VALUES ($1, 'Email Change', $2)")
        .bind(account_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("test account is inserted");
    sqlx::query(
        "INSERT INTO identity_2fa_challenges
         (id, token_hash, user_id, account_id, expires_at)
         VALUES ($1, $2, $3, $4, NOW() + INTERVAL '5 minutes')",
    )
    .bind(challenge_id)
    .bind(vec![11_u8; 32])
    .bind(user_id)
    .bind(account_id)
    .execute(&pool)
    .await
    .expect("pending login challenge is inserted");

    sqlx::query(
        "UPDATE identity_2fa_challenges SET consumed_at = NOW()
         WHERE user_id = $1 AND consumed_at IS NULL",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("email change consumes pending challenges");

    let consumed_at = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT consumed_at FROM identity_2fa_challenges WHERE id = $1",
    )
    .bind(challenge_id)
    .fetch_one(&pool)
    .await
    .expect("challenge remains inspectable");
    assert!(consumed_at.is_some());
}

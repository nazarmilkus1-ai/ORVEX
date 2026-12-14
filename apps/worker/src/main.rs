mod email;

use email::SmtpEmailPublisher;
use orvex_infrastructure_postgres::PostgresServerRepository;
use orvex_worker::OutboxWorker;
use std::{
    env,
    error::Error,
    fs,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::sleep,
};
use tracing_subscriber::EnvFilter;

#[derive(Default)]
struct WorkerMetrics {
    batches_total: AtomicU64,
    batch_errors_total: AtomicU64,
    events_claimed_total: AtomicU64,
    events_published_total: AtomicU64,
    events_retried_total: AtomicU64,
    lease_lost_total: AtomicU64,
    last_batch_timestamp_seconds: AtomicU64,
}

impl WorkerMetrics {
    fn render(&self) -> String {
        format!(
            "# HELP orvex_worker_batches_total Worker batches completed.\n\
             # TYPE orvex_worker_batches_total counter\n\
             orvex_worker_batches_total {}\n\
             # HELP orvex_worker_batch_errors_total Worker batch failures.\n\
             # TYPE orvex_worker_batch_errors_total counter\n\
             orvex_worker_batch_errors_total {}\n\
             # HELP orvex_worker_events_claimed_total Outbox events claimed.\n\
             # TYPE orvex_worker_events_claimed_total counter\n\
             orvex_worker_events_claimed_total {}\n\
             # HELP orvex_worker_events_published_total Outbox events published.\n\
             # TYPE orvex_worker_events_published_total counter\n\
             orvex_worker_events_published_total {}\n\
             # HELP orvex_worker_events_retried_total Outbox events scheduled for retry.\n\
             # TYPE orvex_worker_events_retried_total counter\n\
             orvex_worker_events_retried_total {}\n\
             # HELP orvex_worker_lease_lost_total Outbox leases lost before acknowledgement.\n\
             # TYPE orvex_worker_lease_lost_total counter\n\
             orvex_worker_lease_lost_total {}\n\
             # HELP orvex_worker_last_batch_timestamp_seconds Unix timestamp of the last successful batch poll.\n\
             # TYPE orvex_worker_last_batch_timestamp_seconds gauge\n\
             orvex_worker_last_batch_timestamp_seconds {}\n",
            self.batches_total.load(Ordering::Relaxed),
            self.batch_errors_total.load(Ordering::Relaxed),
            self.events_claimed_total.load(Ordering::Relaxed),
            self.events_published_total.load(Ordering::Relaxed),
            self.events_retried_total.load(Ordering::Relaxed),
            self.lease_lost_total.load(Ordering::Relaxed),
            self.last_batch_timestamp_seconds.load(Ordering::Relaxed),
        )
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    if env::args().nth(1).as_deref() == Some("healthcheck") {
        return healthcheck().await;
    }

    let filter = EnvFilter::try_from_env("ORVEX_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let database_url = required("ORVEX_DATABASE_URL")?;
    let relay = required("ORVEX_SMTP_RELAY")?;
    let username = required("ORVEX_SMTP_USERNAME")?;
    let password = required("ORVEX_SMTP_PASSWORD")?;
    let from = required("ORVEX_EMAIL_FROM")?;
    let public_base_url = required("ORVEX_PUBLIC_BASE_URL")?;
    let port = env::var("ORVEX_SMTP_PORT")
        .unwrap_or_else(|_| "587".to_owned())
        .parse::<u16>()?;
    if port == 0 {
        return Err("ORVEX_SMTP_PORT must be greater than zero".into());
    }
    let poll_ms = env::var("ORVEX_WORKER_POLL_MS")
        .unwrap_or_else(|_| "1000".to_owned())
        .parse::<u64>()?;
    if !(100..=60_000).contains(&poll_ms) {
        return Err("ORVEX_WORKER_POLL_MS must be between 100 and 60000".into());
    }
    let worker_id =
        env::var("ORVEX_WORKER_ID").unwrap_or_else(|_| format!("email-{}", uuid::Uuid::new_v4()));

    let repository = PostgresServerRepository::connect(&database_url, 5).await?;
    let metrics = Arc::new(WorkerMetrics::default());
    let listener = TcpListener::bind("0.0.0.0:9090").await?;
    let metrics_repository = repository.clone();
    let metrics_state = metrics.clone();
    tokio::spawn(async move {
        if let Err(error) = serve_metrics(listener, metrics_repository, metrics_state).await {
            tracing::error!(error = %error, "worker metrics server stopped");
        }
    });

    let publisher =
        SmtpEmailPublisher::new(&relay, port, &username, &password, &from, &public_base_url)?;
    let worker = OutboxWorker::new(repository, publisher, worker_id.clone(), 10, 30)?
        .with_event_types(vec![
            "identity.email_verification_requested".to_owned(),
            "identity.password_reset_requested".to_owned(),
            "identity.account_invitation_requested".to_owned(),
            "identity.new_browser_login_detected".to_owned(),
            "identity.email_change_confirmation_requested".to_owned(),
            "identity.email_change_requested_alert".to_owned(),
            "identity.email_changed_alert".to_owned(),
        ])?;

    tracing::info!(
        worker_id,
        metrics_address = "0.0.0.0:9090",
        "ORVEX SMTP outbox worker started"
    );
    run_worker_loop(&worker, metrics, poll_ms).await
}

async fn run_worker_loop(
    worker: &OutboxWorker<SmtpEmailPublisher>,
    metrics: Arc<WorkerMetrics>,
    poll_ms: u64,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                tracing::info!("ORVEX SMTP outbox worker stopping");
                break;
            }
            result = worker.process_batch() => match result {
                Ok(report) => {
                    metrics.batches_total.fetch_add(1, Ordering::Relaxed);
                    metrics.events_claimed_total.fetch_add(
                        u64::try_from(report.claimed).unwrap_or(u64::MAX),
                        Ordering::Relaxed,
                    );
                    metrics.events_published_total.fetch_add(
                        u64::try_from(report.published).unwrap_or(u64::MAX),
                        Ordering::Relaxed,
                    );
                    metrics.events_retried_total.fetch_add(
                        u64::try_from(report.retried).unwrap_or(u64::MAX),
                        Ordering::Relaxed,
                    );
                    metrics.lease_lost_total.fetch_add(
                        u64::try_from(report.lease_lost).unwrap_or(u64::MAX),
                        Ordering::Relaxed,
                    );
                    metrics
                        .last_batch_timestamp_seconds
                        .store(unix_timestamp(), Ordering::Relaxed);
                    if report.claimed > 0 {
                        tracing::info!(
                            claimed = report.claimed,
                            published = report.published,
                            retried = report.retried,
                            lease_lost = report.lease_lost,
                            "email outbox batch completed"
                        );
                    }
                }
                Err(error) => {
                    metrics.batch_errors_total.fetch_add(1, Ordering::Relaxed);
                    tracing::error!(error = ?error, "email outbox batch failed");
                }
            }
        }

        tokio::select! {
            _ = &mut shutdown => {
                tracing::info!("ORVEX SMTP outbox worker stopping");
                break;
            }
            () = sleep(Duration::from_millis(poll_ms)) => {}
        }
    }

    Ok(())
}

async fn serve_metrics(
    listener: TcpListener,
    repository: PostgresServerRepository,
    metrics: Arc<WorkerMetrics>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    loop {
        let (stream, _) = listener.accept().await?;
        let repository = repository.clone();
        let metrics = metrics.clone();
        tokio::spawn(async move {
            if let Err(error) = handle_metrics_connection(stream, repository, metrics).await {
                tracing::debug!(error = %error, "worker metrics request failed");
            }
        });
    }
}

async fn handle_metrics_connection(
    mut stream: TcpStream,
    repository: PostgresServerRepository,
    metrics: Arc<WorkerMetrics>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut request = [0_u8; 1024];
    let read = stream.read(&mut request).await?;
    let request_line = std::str::from_utf8(&request[..read])
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("");
    let (status, content_type, body) = match request_line.split_whitespace().nth(1) {
        Some("/health/live") => (
            "200 OK",
            "application/json",
            r#"{"status":"alive"}"#.to_owned(),
        ),
        Some("/health/ready") => match repository.ping().await {
            Ok(()) => (
                "200 OK",
                "application/json",
                r#"{"status":"ready","database":"ok"}"#.to_owned(),
            ),
            Err(_) => (
                "503 Service Unavailable",
                "application/json",
                r#"{"status":"not_ready","database":"error"}"#.to_owned(),
            ),
        },
        Some("/metrics") => (
            "200 OK",
            "text/plain; version=0.0.4; charset=utf-8",
            metrics.render(),
        ),
        _ => (
            "404 Not Found",
            "application/json",
            r#"{"error":"not_found"}"#.to_owned(),
        ),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await?;
    Ok(())
}

async fn healthcheck() -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut stream = TcpStream::connect("127.0.0.1:9090").await?;
    stream
        .write_all(b"GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await?;
    if !String::from_utf8_lossy(&response).starts_with("HTTP/1.1 200 OK") {
        return Err("worker readiness check failed".into());
    }
    Ok(())
}

fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn required(name: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
    let file_name = format!("{name}_FILE");
    let direct = env::var(name).ok().filter(|value| !value.trim().is_empty());
    let file = env::var(&file_name)
        .ok()
        .filter(|value| !value.trim().is_empty());
    if direct.is_some() && file.is_some() {
        return Err(format!("{name} and {file_name} must not both be set").into());
    }
    let value = if let Some(path) = file {
        Some(
            fs::read_to_string(&path)
                .map_err(|_| format!("could not read secret file configured by {file_name}"))?,
        )
    } else {
        direct
    };
    value
        .map(|value| value.trim_end_matches(['\r', '\n']).to_owned())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("required environment variable {name} is missing").into())
}

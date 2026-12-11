mod email;

use email::SmtpEmailPublisher;
use orvex_infrastructure_postgres::PostgresServerRepository;
use orvex_worker::OutboxWorker;
use std::{env, error::Error, fs, time::Duration};
use tokio::time::sleep;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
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

    tracing::info!(worker_id, "ORVEX SMTP outbox worker started");
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                tracing::info!("ORVEX SMTP outbox worker stopping");
                break;
            }
            result = worker.process_batch() => match result {
                Ok(report) if report.claimed > 0 => {
                    tracing::info!(
                        claimed = report.claimed,
                        published = report.published,
                        retried = report.retried,
                        lease_lost = report.lease_lost,
                        "email outbox batch completed"
                    );
                }
                Ok(_) => {}
                Err(error) => tracing::error!(error = ?error, "email outbox batch failed"),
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

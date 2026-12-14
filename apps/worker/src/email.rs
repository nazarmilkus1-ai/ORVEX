//! SMTP delivery for identity and account invitation outbox events.

use async_trait::async_trait;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    transport::smtp::authentication::Credentials,
};
use orvex_infrastructure_postgres::OutboxMessage;
use orvex_worker::{EventPublisher, PublishError};

/// SMTP publisher for verification, password recovery and account invitation events.
///
/// SMTP delivery is at-least-once. If the relay accepts a message but the
/// acknowledgement is lost or the worker times out, a retry can send a duplicate.
#[derive(Clone)]
pub struct SmtpEmailPublisher {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    public_base_url: String,
}

impl SmtpEmailPublisher {
    /// Builds an SMTP publisher from deployment configuration.
    ///
    /// # Errors
    ///
    /// Returns an error when the relay, sender address, or credentials are invalid.
    pub fn new(
        relay: &str,
        port: u16,
        username: &str,
        password: &str,
        from: &str,
        public_base_url: &str,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        if public_base_url.trim().is_empty() || !public_base_url.starts_with("https://") {
            return Err("ORVEX_PUBLIC_BASE_URL must be an HTTPS URL".into());
        }
        let from: Mailbox = from.parse()?;
        let credentials = Credentials::new(username.to_owned(), password.to_owned());
        let transport = AsyncSmtpTransport::<Tokio1Executor>::relay(relay)?
            .port(port)
            .credentials(credentials)
            .build();

        Ok(Self {
            transport,
            from,
            public_base_url: public_base_url.trim_end_matches('/').to_owned(),
        })
    }
}

#[async_trait]
impl EventPublisher for SmtpEmailPublisher {
    #[allow(clippy::too_many_lines)]
    async fn publish(&self, event: &OutboxMessage) -> Result<(), PublishError> {
        let payload = &event.payload.0;
        let recipient = payload
            .get("email")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| PublishError::new("email event is missing recipient"))?;
        let (subject, body) = match event.event_type.as_str() {
            "identity.email_verification_requested" => {
                let token = payload
                    .get("verification_token")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| PublishError::new("verification event is missing token"))?;
                (
                    "Confirm your ORVEX email",
                    format!(
                        "Confirm your ORVEX email address by opening this link:\n\n{}/auth/verify-email?token={}\n\nThis link expires in 24 hours and can be used once. If you did not create this account, ignore this email.",
                        self.public_base_url, token
                    ),
                )
            }
            "identity.password_reset_requested" => {
                let token = payload
                    .get("reset_token")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| PublishError::new("password reset event is missing token"))?;
                (
                    "Reset your ORVEX password",
                    format!(
                        "A password reset was requested for your ORVEX account. Open this link to choose a new password:\n\n{}/auth/reset-password?token={}\n\nThis link expires in one hour and can be used once. If you did not request this change, ignore this email.",
                        self.public_base_url, token
                    ),
                )
            }
            "identity.email_change_confirmation_requested" => {
                let token = payload
                    .get("change_token")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| PublishError::new("email change event is missing token"))?;
                (
                    "Confirm your new ORVEX email address",
                    format!(
                        "A request was made to change the email address on your ORVEX account. Confirm the new address by opening this one-time link:\n\n{}/auth/confirm-email-change?token={}\n\nThe link expires in 30 minutes. Your current email remains active until confirmation. If you did not request this change, ignore this message and review your account sessions.",
                        self.public_base_url, token
                    ),
                )
            }
            "identity.email_change_requested_alert" => {
                let new_email = payload
                    .get("new_email")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        PublishError::new("email change alert is missing new address")
                    })?;
                (
                    "Email change requested for your ORVEX account",
                    format!(
                        "A request was made to change your ORVEX account email address to {new_email}. The current address remains active until the new address is confirmed. If you did not make this request, change your password and review active sessions.\n\nOpen ORVEX: {}",
                        self.public_base_url
                    ),
                )
            }
            "identity.email_changed_alert" => {
                let new_email = payload
                    .get("new_email")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        PublishError::new("email changed alert is missing new address")
                    })?;
                (
                    "Your ORVEX account email was changed",
                    format!(
                        "The primary email address for your ORVEX account was changed to {new_email}. All refresh sessions were revoked. If you did not make this change, use account recovery and contact support.\n\nOpen ORVEX: {}",
                        self.public_base_url
                    ),
                )
            }
            "identity.new_browser_login_detected" => {
                let account_name = payload
                    .get("account_name")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        PublishError::new("new-browser event is missing account name")
                    })?;
                (
                    "New sign-in to your ORVEX account",
                    format!(
                        "A sign-in to your ORVEX account was detected from a browser signature not seen in previous sessions.\n\nAccount: {account_name}\n\nIf this was you, no action is required. If you do not recognize this sign-in, open ORVEX, review active sessions, revoke sessions you do not recognize, and change your password.\n\nOpen ORVEX: {}",
                        self.public_base_url
                    ),
                )
            }
            "identity.account_invitation_requested" => {
                let token = payload
                    .get("invitation_token")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| PublishError::new("invitation event is missing token"))?;
                let account_name = payload
                    .get("account_name")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| PublishError::new("invitation event is missing account name"))?;
                let inviter_name = payload
                    .get("inviter_name")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| PublishError::new("invitation event is missing inviter name"))?;
                (
                    "Invitation to join an ORVEX account",
                    format!(
                        "{inviter_name} invited you to join the ORVEX account \"{account_name}\". Sign in with this email address and open the invitation link:\n\n{}/auth/accept-invitation?token={}\n\nThe invitation expires in seven days and can be used once. If you did not expect this invitation, ignore this email.",
                        self.public_base_url, token
                    ),
                )
            }
            _ => return Err(PublishError::new("unsupported email outbox event")),
        };

        let recipient: Mailbox = recipient
            .parse()
            .map_err(|_| PublishError::new("email event has an invalid recipient"))?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(recipient)
            .subject(subject)
            .body(body)
            .map_err(|_| PublishError::new("email message could not be built"))?;

        self.transport
            .send(message)
            .await
            .map_err(|_| PublishError::new("SMTP delivery failed"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publisher_requires_https_public_base_url() {
        assert!(
            SmtpEmailPublisher::new(
                "smtp.example.com",
                587,
                "user",
                "secret",
                "ORVEX <no-reply@example.com>",
                "http://example.com",
            )
            .is_err()
        );
    }
}

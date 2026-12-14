use crate::{config::Config, error::AppError};
use lettre::{
    message::Mailbox, transport::smtp::authentication::Credentials, AsyncSmtpTransport,
    AsyncTransport, Message, Tokio1Executor,
};
pub async fn send_otp(c: &Config, to: &str, code: &str) -> Result<(), AppError> {
    if c.is_development() {
        println!("\n========== LOCAL DEVELOPMENT EMAIL ==========\nTo: {to}\nSubject: Login verification code\nCode: {code}\nExpires in: 5 minutes\n==============================================\n");
        return Ok(());
    }
    let from: Mailbox = c.smtp_from.parse().map_err(|_| AppError::Email)?;
    let to: Mailbox = to.parse().map_err(|_| AppError::Email)?;
    let msg = Message::builder()
        .from(from)
        .to(to)
        .subject("Login verification code")
        .body(format!("Your code is {code}. It expires in 5 minutes."))
        .map_err(|_| AppError::Email)?;
    let b = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&c.smtp_host)
        .map_err(|_| AppError::Email)?
        .port(c.smtp_port);
    let mailer = match (&c.smtp_username, &c.smtp_password) {
        (Some(u), Some(p)) => b
            .credentials(Credentials::new(u.clone(), p.clone()))
            .build(),
        _ => b.build(),
    };
    mailer.send(msg).await.map_err(|e| {
        tracing::error!(error=%e,"SMTP delivery failed");
        AppError::Email
    })?;
    Ok(())
}

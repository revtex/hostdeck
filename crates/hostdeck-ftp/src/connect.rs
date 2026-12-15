//! Opening an FTP session: TCP, then TLS as the plan says (explicit `AUTH TLS`, implicit, or
//! none), then the login, asking for the password through the session's questions.

use std::sync::Arc;
use std::time::Duration;

use hostdeck_core::ftp_plan::{ANONYMOUS, FtpPlan, Security};
use hostdeck_session::{Answer, Event, Events, Question};
use suppaftp::tokio::{AsyncRustlsConnector, AsyncRustlsFtpStream};
use suppaftp::tokio_rustls::{self, rustls};
use suppaftp::types::FileType;
use suppaftp::{FtpError, Status};
use tokio::net::TcpStream;

use crate::files::Files;
use crate::{describe, io_problem};

/// The control connection, with TLS or without.
pub type Stream = AsyncRustlsFtpStream;

/// How long the server has to accept the connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Password tries before giving up.
const ATTEMPTS: usize = 3;

/// Connects and logs in. Questions (the password) and status lines go out through `events`.
pub async fn open(plan: &FtpPlan, events: &Events) -> Result<Files, String> {
    events.status(format!("Connecting to {}:{}\u{2026}", plan.host, plan.port));
    let mut ftp = secure(plan, tcp(plan).await?).await?;
    ftp.set_passive_nat_workaround(true);
    login(&mut ftp, (plan, events)).await?;
    ftp.transfer_type(FileType::Binary).await.map_err(|e| describe(&e))?;
    Files::new(ftp).await
}

async fn tcp(plan: &FtpPlan) -> Result<TcpStream, String> {
    match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect((plan.host.as_str(), plan.port))).await {
        Ok(connected) => connected.map_err(|e| io_problem(&e)),
        Err(_) => Err("the server didn't answer in time".into()),
    }
}

async fn secure(plan: &FtpPlan, tcp: TcpStream) -> Result<Stream, String> {
    match plan.security {
        Security::Implicit => {
            let ftp = Stream::connect_secure_implicit_with_stream(tcp, connector()?, &plan.host)
                .await
                .map_err(|e| not_implicit(&e))?;
            private_data(ftp).await
        }
        Security::Explicit => {
            let plain = Stream::connect_with_stream(tcp).await.map_err(|e| describe(&e))?;
            plain.into_secure(connector()?, &plan.host).await.map_err(|e| no_tls(&e))
        }
        Security::None => Stream::connect_with_stream(tcp).await.map_err(|e| describe(&e)),
    }
}

/// Asks for encrypted file data (RFC 4217), which suppaftp sends only for explicit TLS; the
/// data connections are already TLS on our side.
async fn private_data(mut ftp: Stream) -> Result<Stream, String> {
    for command in ["PBSZ 0", "PROT P"] {
        ftp.custom_command(command, &[Status::CommandOk]).await.map_err(|e| describe(&e))?;
    }
    Ok(ftp)
}

/// Why implicit TLS failed; a server that spoke plain FTP instead gets a hint about the setting.
fn not_implicit(error: &FtpError) -> String {
    match error {
        FtpError::SecureError(why) if why.contains("corrupt message") => "the server didn't start with \
            encryption; it may want FTPS, Explicit TLS (usually on port 21) instead of Implicit"
            .into(),
        other => describe(other),
    }
}

/// Why switching to TLS failed; a server without it gets a hint about the setting.
fn no_tls(error: &FtpError) -> String {
    match error {
        FtpError::UnexpectedResponse(_) => "the server doesn't offer encryption (AUTH TLS); to log in \
            without it, set the connection's Encryption to None"
            .into(),
        other => describe(other),
    }
}

/// TLS checked against the system's trusted certificates (and `SSL_CERT_FILE` when set).
fn connector() -> Result<AsyncRustlsConnector, String> {
    let mut roots = rustls::RootCertStore::empty();
    let (added, _) = roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if added == 0 {
        return Err("no trusted certificates were found on this computer".into());
    }
    let config = rustls::ClientConfig::builder_with_provider(ring_provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(AsyncRustlsConnector::from(tokio_rustls::TlsConnector::from(Arc::new(config))))
}

/// rustls's ring backend. rustls 0.23.48 deprecated it for lacking post-quantum key exchange;
/// the other backend, aws-lc-rs, carries OpenSSL-derived code (see Decisions in
/// docs/architecture.md), so ring stays, approved by the user. This is the only use.
#[allow(deprecated)]
fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Logs in: anonymously without asking, otherwise with the saved or typed password, asking
/// again when the server refuses it.
async fn login(ftp: &mut Stream, (plan, events): (&FtpPlan, &Events)) -> Result<(), String> {
    if plan.user == ANONYMOUS {
        return ftp.login(ANONYMOUS, "anonymous@").await.map_err(|e| describe(&e));
    }
    for attempt in 0..ATTEMPTS {
        let question = Question::Password { who: who(plan), key: plan.secret.clone(), retry: attempt > 0 };
        let Answer::Secret { value, save } = events.ask(question).await else {
            return Err("the login was cancelled".into());
        };
        match ftp.login(plan.user.as_str(), value.as_str()).await {
            Ok(()) => {
                saved(plan, (events, value, save));
                return Ok(());
            }
            Err(FtpError::UnexpectedResponse(r)) if r.status == Status::NotLoggedIn => {}
            Err(other) => return Err(describe(&other)),
        }
    }
    Err("the server didn't accept the password".into())
}

/// Asks the window to keep a password that worked, if the user wanted it kept.
fn saved(plan: &FtpPlan, (events, secret, save): (&Events, String, bool)) {
    if save {
        let label = format!("Hostdeck: password for {}", who(plan));
        events.send(Event::SaveSecret { key: plan.secret.clone(), label, secret });
    }
}

fn who(plan: &FtpPlan) -> String {
    format!("{}@{}", plan.user, plan.host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_trust_store_loads() {
        assert!(connector().is_ok());
        let refused = FtpError::UnexpectedResponse(suppaftp::types::Response {
            status: Status::CommandNotImplemented,
            body: b"502 Not implemented".to_vec(),
        });
        assert!(no_tls(&refused).contains("Encryption to None"));
        let plain = FtpError::SecureError("received corrupt message of type InvalidContentType".into());
        assert!(not_implicit(&plain).contains("Explicit TLS"));
    }
}

//! Opening the RFB session: the stream, the handshake and the password, asked again when the
//! server refuses it. A password that worked is saved when the user asked for that.

use std::future::Future;
use std::sync::{Arc, Mutex};

use hostdeck_core::vnc_plan::VncPlan;
use hostdeck_session::{Answer, Event, Events, Question, Stream};
use vnc::{PixelFormat, VncClient, VncConnector, VncEncoding, VncError};

use crate::Connect;

/// Passwords tried before giving up.
const ATTEMPTS: u32 = 3;

/// The encodings asked for, best first, then the extras: the remote pointer's picture and
/// screen size changes.
const ENCODINGS: [VncEncoding; 8] = [
    VncEncoding::Tight,
    VncEncoding::Zrle,
    VncEncoding::Trle,
    VncEncoding::CopyRect,
    VncEncoding::Raw,
    VncEncoding::CursorPseudo,
    VncEncoding::DesktopSizePseudo,
    VncEncoding::ExtendedDesktopSizePseudo,
];

/// A password the user typed, and whether to keep it.
type Typed = Arc<Mutex<Option<(String, bool)>>>;

/// Connects and logs in.
pub async fn login(connect: &Connect, (plan, events): (&VncPlan, &Events)) -> Result<VncClient, String> {
    for attempt in 0..ATTEMPTS {
        let stream = connect(events.clone()).await?;
        events.status(format!("Starting VNC with {}\u{2026}", plan.label));
        let typed = Typed::default();
        let asking =
            Asking { plan: plan.clone(), events: events.clone(), retry: attempt > 0, typed: typed.clone() };
        match handshake(stream, password(asking)).await {
            Ok(client) => return Ok(saved(client, (plan, events, &typed))),
            Err(error) if refused(&error, &typed) => {}
            Err(VncError::NoPassword) => return Err("the login was cancelled".into()),
            Err(other) => return Err(describe(other)),
        }
    }
    Err("the server didn't accept the password".into())
}

/// Whether the server refused the password. RFB 3.8 servers give a reason, which vnc-rs
/// passes on as a general error, so one that follows a typed password counts as a refusal.
fn refused(error: &VncError, typed: &Typed) -> bool {
    let asked = typed.lock().is_ok_and(|typed| typed.is_some());
    matches!(error, VncError::WrongPassword) || (asked && matches!(error, VncError::General(_)))
}

/// What went wrong, in words: a server's own message as it is.
fn describe(error: VncError) -> String {
    match error {
        VncError::General(message) => message,
        other => other.to_string(),
    }
}

async fn handshake<F>(stream: Stream, password: F) -> Result<VncClient, VncError>
where
    F: Future<Output = Result<String, VncError>> + Send + Sync + 'static,
{
    let mut connector = VncConnector::new(stream)
        .set_auth_method(password)
        .allow_shared(true)
        .set_pixel_format(PixelFormat::bgra());
    for encoding in ENCODINGS {
        connector = connector.add_encoding(encoding);
    }
    connector.build()?.try_start().await?.finish()
}

/// What asking for the password needs.
struct Asking {
    plan: VncPlan,
    events: Events,
    retry: bool,
    typed: Typed,
}

/// The password, asked only if the server wants one: the window answers with the saved one
/// first, unless the last try failed.
async fn password(asking: Asking) -> Result<String, VncError> {
    let (key, who) = (asking.plan.secret.clone(), who(&asking.plan));
    let answer = asking.events.ask(Question::Password { who, key, retry: asking.retry }).await;
    let Answer::Secret { value, save } = answer else { return Err(VncError::NoPassword) };
    if let Ok(mut typed) = asking.typed.lock() {
        *typed = Some((value.clone(), save));
    }
    Ok(value)
}

/// Asks the window to keep the password that worked, if the user wanted it kept.
fn saved(client: VncClient, (plan, events, typed): (&VncPlan, &Events, &Typed)) -> VncClient {
    let typed = typed.lock().ok().and_then(|mut typed| typed.take());
    if let Some((secret, true)) = typed {
        let label = format!("Hostdeck: VNC password for {}", who(plan));
        events.send(Event::SaveSecret { key: plan.secret.clone(), label, secret });
    }
    client
}

fn who(plan: &VncPlan) -> String {
    format!("{}:{}", plan.host, plan.port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_follow_a_typed_password() {
        let typed = Typed::default();
        let reason = || VncError::General("Authentication failure".into());
        assert!(refused(&VncError::WrongPassword, &typed) && !refused(&reason(), &typed));
        *typed.lock().unwrap() = Some(("secret".into(), false));
        assert!(refused(&reason(), &typed) && !refused(&VncError::ConnectError, &typed));
        assert_eq!(describe(reason()), "Authentication failure");
    }
}

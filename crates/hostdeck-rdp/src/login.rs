//! Opening the RDP session. Each try opens the stream and checks the server's certificate
//! first; then it asks what is still missing: the user name (when the connection has none) and
//! the password (the saved one, or asked again when the server refused one); then it logs in,
//! with NLA or the server's own login after TLS. A password that worked is saved when the user
//! asked for that.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use hostdeck_core::rdp_plan::{self, RdpPlan};
use hostdeck_session::{Answer, Connect, Event, Events, Question, Stream};
use ironrdp::connector::sspi::generator::NetworkRequest;
use ironrdp::connector::{
    ClientConnector, ConnectionOutcome, ConnectionResult, ConnectorError, ConnectorErrorKind,
    ConnectorResult, ServerName, general_err,
};
use ironrdp_tls::TlsStream;
use ironrdp_tokio::{NetworkClient, ShouldUpgrade, TokioFramed, Upgraded};

use crate::Sendable;
use crate::certificate::{self, Unvouched};
use crate::clipboard::{self, Notes};
use crate::config::{self, Login};

/// Passwords tried before giving up.
pub(crate) const ATTEMPTS: u32 = 3;

/// The connection, framed for reading and writing RDP messages.
pub type Framed = TokioFramed<TlsStream<Stream>>;

/// A session that is logged in.
pub struct Connected {
    pub framed: Framed,
    pub result: ConnectionResult,
}

/// How long a server is sure to wait for the login: a try that waited longer for the user
/// and then failed is made again once, without asking again.
const PATIENCE: Duration = Duration::from_secs(5);

/// Why a try failed.
enum Failure {
    /// The server refused the login; the detail says how.
    Refused(String),
    /// A failure after the connection waited for the user, perhaps longer than the server would.
    Late(String),
    Other(String),
}

impl Failure {
    fn message(self) -> String {
        match self {
            Failure::Refused(detail) => format!("the server didn't accept the login ({detail})"),
            Failure::Late(why) | Failure::Other(why) => why,
        }
    }

    /// A failure other than a refusal counts as late when the try waited too long.
    fn late(self, waited: bool) -> Failure {
        match self {
            Failure::Other(why) if waited => Failure::Late(why),
            failure => failure,
        }
    }
}

/// Connects and logs in.
pub async fn login(
    connect: &Connect,
    (plan, events, notes): (&RdpPlan, &Events, &Notes),
) -> Result<Connected, String> {
    let mut asked = Asked::default();
    let (mut refusals, mut reconnected) = (0, false);
    loop {
        match attempt(connect, (plan, events, notes), &mut asked).await {
            Ok(connected) => return Ok(asked.keep((plan, events), connected)),
            Err(Failure::Refused(_)) if refusals + 1 < ATTEMPTS => {
                refusals += 1;
                asked.refused();
            }
            Err(Failure::Late(_)) if !reconnected => reconnected = true,
            Err(failure) => return Err(failure.message()),
        }
    }
}

/// One try on a new stream: TLS and the certificate, then what is still to be asked, then
/// the login.
async fn attempt(
    connect: &Connect,
    (plan, events, notes): (&RdpPlan, &Events, &Notes),
    asked: &mut Asked,
) -> Result<Connected, Failure> {
    let stream = connect(events.clone()).await.map_err(Failure::Other)?;
    let opened = Instant::now();
    events.status(format!("Starting RDP with {}\u{2026}", plan.label));
    let connector = ClientConnector::new(config::config(plan), any_address())
        .with_static_channel(clipboard::channel(notes));
    let framed = TokioFramed::new(stream);
    let mut secured = secure(framed, (connector, &asked.unvouched, plan, events)).await?;
    let login = asked.fill(plan, events).await.map_err(Failure::Other)?;
    config::sign_in(&mut secured.connector.config, login);
    finish(secured, &plan.host).await.map_err(|failure| failure.late(opened.elapsed() > PATIENCE))
}

/// What the user has told this login so far.
#[derive(Default)]
struct Asked {
    /// The domain and user name.
    user: Option<(Option<String>, String)>,
    /// The password and whether to keep it.
    password: Option<(String, bool)>,
    /// The server refused a password, so the next is asked rather than taken from the keyring.
    retry: bool,
    unvouched: Unvouched,
}

impl Asked {
    /// The login, asking for what is still missing.
    async fn fill(&mut self, plan: &RdpPlan, events: &Events) -> Result<Login, String> {
        if self.user.is_none() {
            self.user = Some(user(plan, events).await?);
        }
        if self.password.is_none() {
            self.password = Some(password(plan, (events, self.retry)).await?);
        }
        let (domain, user) = self.user.clone().unwrap_or_default();
        let password = self.password.as_ref().map(|(password, _)| password.clone()).unwrap_or_default();
        Ok(Login { domain, user, password })
    }

    fn refused(&mut self) {
        self.password = None;
        self.retry = true;
    }

    /// Keeps the password that worked, if the user asked for that.
    fn keep(&mut self, (plan, events): (&RdpPlan, &Events), connected: Connected) -> Connected {
        if let Some(password) = self.password.take() {
            keep(plan, events, password);
        }
        connected
    }
}

/// The user name and domain: the connection's, or asked.
pub(crate) async fn user(plan: &RdpPlan, events: &Events) -> Result<(Option<String>, String), String> {
    if let Some(user) = &plan.user {
        return Ok((plan.domain.clone(), user.clone()));
    }
    let prompts = vec![("User name (DOMAIN\\user for a domain account)".to_string(), true)];
    let question = Question::Prompts { who: who(plan), instructions: String::new(), prompts };
    let Answer::Replies(replies) = events.ask(question).await else {
        return Err("the login was cancelled".into());
    };
    let (domain, user) = rdp_plan::split_login(replies.first().map(String::as_str));
    user.map(|user| (domain, user)).ok_or_else(|| "no user name was given".into())
}

/// The password and whether to keep it: the window answers with the saved one first, unless
/// the last try failed.
pub(crate) async fn password(
    plan: &RdpPlan,
    (events, retry): (&Events, bool),
) -> Result<(String, bool), String> {
    let question = Question::Password { who: who(plan), key: plan.secret.clone(), retry };
    match events.ask(question).await {
        Answer::Secret { value, save } => Ok((value, save)),
        _ => Err("the login was cancelled".into()),
    }
}

/// Asks the window to keep the password that worked, if the user wanted it kept.
pub(crate) fn keep(plan: &RdpPlan, events: &Events, (secret, save): (String, bool)) {
    if save {
        let label = format!("Hostdeck: RDP password for {}", who(plan));
        events.send(Event::SaveSecret { key: plan.secret.clone(), label, secret });
    }
}

fn who(plan: &RdpPlan) -> String {
    format!("{}:{}", plan.host, plan.port)
}

/// Checks the server's certificate without logging in, and gives its fingerprint: for
/// FreeRDP, which is then told to accept only that certificate.
pub async fn vouch(stream: Stream, (plan, events): (&RdpPlan, &Events)) -> Result<String, String> {
    let connector = ClientConnector::new(config::config(plan), any_address());
    let unvouched = Unvouched::default();
    let framed = TokioFramed::new(stream);
    let secured = secure(framed, (connector, &unvouched, plan, events)).await.map_err(Failure::message)?;
    secured.fingerprint.ok_or_else(|| "the server sent no certificate".into())
}

/// The client address the server is told: any, as it can't see through the routes anyway.
fn any_address() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
}

/// The connection after TLS, before the login.
struct Secured {
    framed: Framed,
    connector: ClientConnector,
    upgraded: Upgraded,
    /// The server's public key, which NLA binds the login to.
    key: Vec<u8>,
    /// The certificate's SHA-256 fingerprint.
    fingerprint: Option<String>,
}

/// Negotiates, then switches to TLS and checks the server's certificate.
async fn secure(
    mut framed: TokioFramed<Stream>,
    (mut connector, unvouched, plan, events): (ClientConnector, &Unvouched, &RdpPlan, &Events),
) -> Result<Secured, Failure> {
    let begin: Sendable<'_, ConnectorResult<ShouldUpgrade>> =
        Box::pin(ironrdp_tokio::connect_begin(&mut framed, &mut connector));
    let upgrade = begin.await.map_err(failure)?;
    unvouched.forget();
    let stream = framed.into_inner_no_leftover();
    let (tls, cert) =
        ironrdp_tls::upgrade_with_certificate_validation_callback(stream, &plan.host, unvouched.callback())
            .await
            .map_err(|e| Failure::Other(format!("the TLS handshake failed: {e}")))?;
    certificate::check(unvouched, ((&plan.host, plan.port), events)).await.map_err(Failure::Other)?;
    let fingerprint = certificate::presented(&tls);
    let no_key = || Failure::Other("the server's certificate has no usable public key".into());
    let key = ironrdp_tls::extract_tls_server_public_key(&cert).ok_or_else(no_key)?.to_vec();
    let upgraded = ironrdp_tokio::mark_as_upgraded(upgrade, &mut connector);
    Ok(Secured { framed: TokioFramed::new(tls), connector, upgraded, key, fingerprint })
}

/// Logs in and finishes the connection sequence.
async fn finish(mut secured: Secured, host: &str) -> Result<Connected, Failure> {
    let mut kerberos = NoKerberos;
    let finalize: Sendable<'_, ConnectorResult<ConnectionOutcome>> =
        Box::pin(ironrdp_tokio::connect_finalize(
            secured.upgraded,
            secured.connector,
            &mut secured.framed,
            &mut kerberos,
            ServerName::new(host),
            secured.key,
            None,
        ));
    let outcome = finalize.await.map_err(failure)?;
    let result = outcome.into_connected().map_err(failure)?;
    Ok(Connected { framed: secured.framed, result })
}

/// A refused login, or another failure, in words.
fn failure(error: ConnectorError) -> Failure {
    let detail = error.report().to_string();
    match error.kind() {
        ConnectorErrorKind::Credssp(_) | ConnectorErrorKind::AccessDenied => Failure::Refused(detail),
        _ => Failure::Other(detail),
    }
}

/// NLA logs in with NTLM; Kerberos, which would need the network, isn't offered.
struct NoKerberos;

impl NetworkClient for NoKerberos {
    fn send(&mut self, _: &NetworkRequest) -> impl Future<Output = ConnectorResult<Vec<u8>>> {
        std::future::ready(Err(general_err!("Kerberos logins aren't supported")))
    }
}

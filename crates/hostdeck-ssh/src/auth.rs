//! Logging in to one server: key file, ssh-agent, default keys, keyboard-interactive (one-time
//! codes), then password, as far as the server allows each. Passwords come from the keyring
//! or the user; one the user asked to keep is saved once it has worked.

use std::sync::Arc;

use hostdeck_core::ssh_plan::Hop;
use hostdeck_session::{Answer, Event, Events, Question};
use russh::MethodKind;
use russh::client::{AuthResult, Handle, KeyboardInteractiveAuthResponse, Prompt};
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::AgentClient;
use russh::keys::{HashAlg, PrivateKeyWithHashAlg};

use crate::error::Failure;
use crate::host_keys::HostCheck;
use crate::keys;

/// Password attempts before giving up.
const PASSWORD_TRIES: usize = 3;
/// Keyboard-interactive rounds before giving up (some servers ask several questions).
const PROMPT_ROUNDS: usize = 10;

/// Logs in to `hop` on an open connection.
pub async fn login(session: &mut Handle<HostCheck>, hop: &Hop, events: &Events) -> Result<(), Failure> {
    let user = hop.user.clone().unwrap_or_else(local_user);
    let mut login =
        Login { session, hop, events, user, remaining: None, partial: false, password_tries: 0, keep: None };
    if login.keys().await? || login.prompts().await? || login.password().await? {
        login.save_kept();
        return Ok(());
    }
    Err(Failure(format!("no login method worked for {}@{}", login.user, hop.host)))
}

/// The local user name, which SSH uses when none is set.
fn local_user() -> String {
    std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).unwrap_or_else(|_| "root".into())
}

struct Login<'a> {
    session: &'a mut Handle<HostCheck>,
    hop: &'a Hop,
    events: &'a Events,
    user: String,
    /// What the server still accepts; `None` until it has said.
    remaining: Option<Vec<MethodKind>>,
    /// A key was accepted but the server wants more (such as a one-time code).
    partial: bool,
    password_tries: usize,
    /// The last password typed, when the user asked to keep it; saved only after it works.
    keep: Option<String>,
}

impl Login<'_> {
    fn allows(&self, method: MethodKind) -> bool {
        self.remaining.as_ref().is_none_or(|methods| methods.contains(&method))
    }

    /// Notes what the server said; true when the login is complete.
    fn record(&mut self, result: AuthResult) -> bool {
        match result {
            AuthResult::Success => true,
            AuthResult::Failure { remaining_methods, partial_success } => {
                self.remaining = Some(remaining_methods.to_vec());
                self.partial |= partial_success;
                false
            }
        }
    }

    async fn rsa_hash(&self) -> Option<HashAlg> {
        self.session.best_supported_rsa_hash().await.ok().flatten().flatten()
    }

    fn wants_key(&self) -> bool {
        !self.partial && self.allows(MethodKind::PublicKey)
    }

    async fn keys(&mut self) -> Result<bool, Failure> {
        if let Some(path) = self.hop.identity_file.clone() {
            return Ok(self.key_file(&path).await? || self.agent().await?);
        }
        if self.agent().await? {
            return Ok(true);
        }
        for path in keys::default_keys() {
            if self.key_file(&path).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn key_file(&mut self, path: &str) -> Result<bool, Failure> {
        if !self.wants_key() {
            return Ok(false);
        }
        let Some(key) = keys::load(path, self.events).await else { return Ok(false) };
        let key = PrivateKeyWithHashAlg::new(Arc::new(key), self.rsa_hash().await);
        let result = match keys::certificate(path) {
            Some(cert) => self.session.authenticate_openssh_cert(&self.user, key, cert).await?,
            None => self.session.authenticate_publickey(&self.user, key).await?,
        };
        Ok(self.record(result))
    }

    async fn agent(&mut self) -> Result<bool, Failure> {
        let Ok(mut agent) = AgentClient::connect_env().await else { return Ok(false) };
        let identities = agent.request_identities().await.unwrap_or_default();
        let hash = self.rsa_hash().await;
        for identity in identities {
            let AgentIdentity::PublicKey { key, .. } = identity else { continue };
            if !self.wants_key() {
                break;
            }
            let signed = self.session.authenticate_publickey_with(&self.user, key, hash, &mut agent).await;
            if signed.is_ok_and(|result| self.record(result)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Keyboard-interactive: the server's own questions, such as a one-time code.
    async fn prompts(&mut self) -> Result<bool, Failure> {
        if !self.allows(MethodKind::KeyboardInteractive) {
            return Ok(false);
        }
        let mut reply = self.session.authenticate_keyboard_interactive_start(&self.user, None).await?;
        for _ in 0..PROMPT_ROUNDS {
            let (instructions, prompts) = match reply {
                KeyboardInteractiveAuthResponse::Success => return Ok(true),
                KeyboardInteractiveAuthResponse::Failure { remaining_methods, partial_success } => {
                    return Ok(self.record(AuthResult::Failure { remaining_methods, partial_success }));
                }
                KeyboardInteractiveAuthResponse::InfoRequest { instructions, prompts, .. } => {
                    (instructions, prompts)
                }
            };
            let replies = self.answer(instructions, prompts).await?;
            reply = self.session.authenticate_keyboard_interactive_respond(replies).await?;
        }
        Ok(false)
    }

    /// A lone hidden "Password:" prompt is treated as a password (so the keyring is used);
    /// anything else is shown to the user as it is.
    async fn answer(&mut self, instructions: String, prompts: Vec<Prompt>) -> Result<Vec<String>, Failure> {
        if let [only] = prompts.as_slice()
            && !only.echo
            && only.prompt.to_lowercase().contains("password")
        {
            return Ok(vec![self.ask_password().await?]);
        }
        let prompts = prompts.into_iter().map(|p| (p.prompt, p.echo)).collect();
        let question = Question::Prompts { who: self.who(), instructions, prompts };
        match self.events.ask(question).await {
            Answer::Replies(replies) => Ok(replies),
            _ => Err("login cancelled".into()),
        }
    }

    async fn password(&mut self) -> Result<bool, Failure> {
        while self.allows(MethodKind::Password) && self.password_tries < PASSWORD_TRIES {
            let password = self.ask_password().await?;
            let result = self.session.authenticate_password(&self.user, &password).await?;
            if self.record(result) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Asks for the password; the window answers from the keyring the first time round.
    async fn ask_password(&mut self) -> Result<String, Failure> {
        let retry = self.password_tries > 0;
        self.password_tries += 1;
        let question = Question::Password { who: self.who(), key: self.hop.secret.clone(), retry };
        match self.events.ask(question).await {
            Answer::Secret { value, save } => {
                self.keep = save.then(|| value.clone());
                Ok(value)
            }
            _ => Err("login cancelled".into()),
        }
    }

    /// Asks the window to save the password the user wanted kept, now that it has worked.
    fn save_kept(&mut self) {
        let Some(secret) = self.keep.take() else { return };
        let label = format!("Hostdeck: password for {}", self.who());
        self.events.send(Event::SaveSecret { key: self.hop.secret.clone(), label, secret });
    }

    fn who(&self) -> String {
        format!("{}@{}", self.user, self.hop.host)
    }
}

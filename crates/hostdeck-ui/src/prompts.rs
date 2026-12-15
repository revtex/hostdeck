//! Dialogs for what an SSH session asks: trusting a host seen for the first time, a password or
//! key passphrase (with "Save in Keyring"), and a server's own prompts such as one-time codes.
//! Saved passwords are used without asking, unless the server just turned one down.

use hostdeck_core::app_settings::PasswordStore;
use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use hostdeck_session::{Answer, Question};
use tokio::sync::oneshot;

use crate::ui::Ui;

type Reply = oneshot::Sender<Answer>;

/// Answers a session's questions over `parent` (the terminal that asked).
pub struct Asker {
    pub ui: Rc<Ui>,
    pub parent: gtk::Widget,
}

/// A password or passphrase question.
struct SecretAsk {
    heading: &'static str,
    body: String,
    key: String,
    retry: bool,
}

impl Asker {
    pub async fn answer(&self, question: Question, reply: Reply) {
        match question {
            Question::UnknownHost { host, port, algorithm, fingerprint } => {
                self.trust(&trust_body(&host, port, (&algorithm, &fingerprint)), reply);
            }
            Question::Password { who, key, retry } => {
                let ask =
                    SecretAsk { heading: "Password", body: format!("The password for {who}"), key, retry };
                self.secret(ask, reply).await;
            }
            Question::Passphrase { path, key, retry } => {
                let ask = SecretAsk {
                    heading: "Key Passphrase",
                    body: format!("The passphrase of {path}"),
                    key,
                    retry,
                };
                self.secret(ask, reply).await;
            }
            Question::Prompts { who, instructions, prompts } => {
                self.prompts(&format!("{who}\n{instructions}"), prompts, reply)
            }
        }
    }

    fn trust(&self, body: &str, reply: Reply) {
        let dialog = alert("Trust This Host?", body);
        dialog.set_body_use_markup(true);
        dialog.add_responses(&[
            ("cancel", "Cancel"),
            ("once", "Connect Once"),
            ("save", "Trust and Connect"),
        ]);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        on_response(&dialog, reply, |response| match response {
            "save" => Answer::Trust { save: true },
            "once" => Answer::Trust { save: false },
            _ => Answer::Cancel,
        });
        dialog.present(Some(&self.parent));
    }

    async fn secret(&self, ask: SecretAsk, reply: Reply) {
        crate::vault_ui::ready(&self.ui).await;
        if !ask.retry
            && let Some(saved) = self.ui.background.secret(ask.key.clone()).await
        {
            let _ = reply.send(Answer::Secret { value: saved, save: false });
            return;
        }
        let problem = self.ui.background.password_problem().await;
        self.secret_dialog(&ask, problem, reply);
    }

    fn save_title(&self) -> &'static str {
        match self.ui.background.passwords().choice() {
            PasswordStore::Keyring => "Save in Keyring",
            PasswordStore::Vault => "Save in Vault",
        }
    }

    fn secret_dialog(&self, ask: &SecretAsk, problem: Option<String>, reply: Reply) {
        let body = if ask.retry {
            format!("That didn\u{2019}t work. {}:", ask.body)
        } else {
            format!("{}:", ask.body)
        };
        let dialog = connect_dialog(ask.heading, &body);
        let entry = adw::PasswordEntryRow::builder().title(ask.heading).activates_default(true).build();
        let save = adw::SwitchRow::builder().title(self.save_title()).sensitive(problem.is_none()).build();
        save.set_subtitle(problem.as_deref().unwrap_or_default());
        dialog.set_extra_child(Some(&boxed_list(&[entry.upcast_ref(), save.upcast_ref()])));
        let e = entry.clone();
        on_response(&dialog, reply, move |response| match response {
            "connect" => Answer::Secret { value: e.text().to_string(), save: save.is_active() },
            _ => Answer::Cancel,
        });
        dialog.present(Some(&self.parent));
        entry.grab_focus();
    }

    /// The server's own questions; hidden ones get password rows.
    fn prompts(&self, body: &str, prompts: Vec<(String, bool)>, reply: Reply) {
        if prompts.is_empty() {
            let _ = reply.send(Answer::Replies(Vec::new()));
            return;
        }
        let dialog = connect_dialog("Login", body.trim());
        let rows: Vec<adw::EntryRow> = prompts.iter().map(|(label, echo)| prompt_row(label, *echo)).collect();
        let widgets: Vec<&gtk::Widget> = rows.iter().map(|r| r.upcast_ref()).collect();
        dialog.set_extra_child(Some(&boxed_list(&widgets)));
        let first = rows[0].clone();
        on_response(&dialog, reply, move |response| match response {
            "connect" => Answer::Replies(rows.iter().map(|r| r.text().to_string()).collect()),
            _ => Answer::Cancel,
        });
        dialog.present(Some(&self.parent));
        first.grab_focus();
    }
}

/// The body of the trust question, as Pango markup.
fn trust_body(host: &str, port: u16, (algorithm, fingerprint): (&str, &str)) -> String {
    let where_ = if port == 22 { host.to_string() } else { format!("{host} (port {port})") };
    format!(
        "Hostdeck hasn\u{2019}t connected to <b>{}</b> before, so it can\u{2019}t tell yet whether this is \
         really that server. If you can, check that the server\u{2019}s key is:\n\n<tt>{}</tt>\n{}",
        glib::markup_escape_text(&where_),
        glib::markup_escape_text(fingerprint),
        glib::markup_escape_text(algorithm),
    )
}

fn alert(heading: &str, body: &str) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.set_close_response("cancel");
    dialog
}

/// An alert with Cancel and Connect (the default).
fn connect_dialog(heading: &str, body: &str) -> adw::AlertDialog {
    let dialog = alert(heading, body);
    dialog.add_responses(&[("cancel", "Cancel"), ("connect", "Connect")]);
    dialog.set_response_appearance("connect", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("connect"));
    dialog
}

fn prompt_row(label: &str, echo: bool) -> adw::EntryRow {
    let label = label.trim().trim_end_matches(':');
    let row: adw::EntryRow = if echo { adw::EntryRow::new() } else { adw::PasswordEntryRow::new().upcast() };
    row.set_title(label);
    row.set_activates_default(true);
    row
}

fn boxed_list(rows: &[&gtk::Widget]) -> gtk::ListBox {
    let list =
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    rows.iter().for_each(|row| list.append(*row));
    list
}

/// Sends the answer `read` makes from the response, once.
fn on_response(dialog: &adw::AlertDialog, reply: Reply, read: impl Fn(&str) -> Answer + 'static) {
    let reply = Cell::new(Some(reply));
    dialog.connect_response(None, move |_, response| {
        if let Some(reply) = reply.take() {
            let _ = reply.send(read(response));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_body_escapes_and_shows_odd_ports() {
        let body = trust_body("a<b", 2222, ("ssh-ed25519", "SHA256:x&y"));
        assert!(body.contains("a&lt;b (port 2222)") && body.contains("SHA256:x&amp;y"));
        assert!(trust_body("h", 22, ("k", "f")).contains("<b>h</b>"));
    }
}

//! What a pane's output passes through before the terminal shows it: keyword highlighting (the
//! app's rules), the connection's expect rules (whose replies are typed for the user) and its
//! session log, a plain text file with hidden answers masked.

use std::borrow::Cow;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

use gtk::glib;
use hostdeck_automation::{Expecter, Highlighter, LogText, Visible};
use hostdeck_core::naming;

use crate::connect_prep::Ready;
use crate::ui::Ui;

#[derive(Default)]
pub struct PaneOutput {
    highlight: Option<Highlighter>,
    expect: Option<(Visible, Expecter)>,
    log: Option<SessionLog>,
}

impl PaneOutput {
    /// The pipeline for a connection about to open, or why its expect rules can't run. A log
    /// that can't be opened is left out, with the reason as the second value.
    pub fn new(ui: &Ui, ready: &Ready) -> Result<(PaneOutput, Option<String>), String> {
        let settings = &ready.spec.settings;
        let expect = match settings.expect.as_deref().filter(|rules| !rules.is_empty()) {
            Some(rules) => Some((Visible::default(), Expecter::new(rules)?)),
            None => None,
        };
        let rules = ui.state.borrow().settings.highlights.clone();
        let highlight = Highlighter::new(&rules).ok().filter(|h| !h.is_empty());
        let (log, problem) = match settings.session_log.unwrap_or(false) {
            true => SessionLog::open(ui, ready).map_or_else(|e| (None, Some(e)), |log| (Some(log), None)),
            false => (None, None),
        };
        Ok((PaneOutput { highlight, expect, log }, problem))
    }

    /// What to show for `bytes`, and the replies to type.
    pub fn take<'a>(&mut self, bytes: &'a [u8]) -> (Cow<'a, [u8]>, Vec<String>) {
        if let Some(log) = &mut self.log {
            log.write(bytes);
        }
        let replies = match &mut self.expect {
            Some((visible, expecter)) => expecter.feed(&visible.feed(bytes)),
            None => Vec::new(),
        };
        let shown = match &mut self.highlight {
            Some(highlighter) => Cow::Owned(highlighter.apply(bytes)),
            None => Cow::Borrowed(bytes),
        };
        (shown, replies)
    }

    /// Writes the end of the log.
    pub fn finish(&mut self) {
        if let Some(mut log) = self.log.take() {
            let rest = log.text.finish();
            let _ = log.file.write_all(rest.as_bytes());
        }
    }
}

struct SessionLog {
    file: File,
    text: LogText,
}

impl SessionLog {
    fn open(ui: &Ui, ready: &Ready) -> Result<SessionLog, String> {
        let folder = log_folder(ui);
        let problem = |e: std::io::Error| {
            format!("the session log couldn\u{2019}t be opened in {}: {e}", folder.display())
        };
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(problem)?;
        let now = glib::DateTime::now_local()
            .and_then(|t| t.format("%Y-%m-%d %H.%M.%S"))
            .map_err(|e| e.to_string())?;
        let name = format!("{} {now}.log", ready.spec.title.replace('/', "-"));
        let mut options = std::fs::OpenOptions::new();
        let file = options.create(true).append(true).mode(0o600).open(folder.join(name)).map_err(problem)?;
        let mut text = LogText::default();
        ready.secrets.iter().for_each(|secret| text.hide(secret));
        let mut log = SessionLog { file, text };
        let _ = writeln!(log.file, "Hostdeck session log: {}, {now}", ready.spec.title);
        Ok(log)
    }

    fn write(&mut self, bytes: &[u8]) {
        let lines = self.text.feed(bytes);
        if !lines.is_empty() {
            let _ = self.file.write_all(lines.as_bytes());
        }
    }
}

/// The folder chosen in the preferences, or Hostdeck's own.
fn log_folder(ui: &Ui) -> PathBuf {
    let chosen = ui.state.borrow().settings.log_folder.clone();
    chosen.map(|f| naming::expand_home(f.trim())).unwrap_or_else(naming::default_log_dir)
}

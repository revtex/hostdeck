//! The clipboard channel, for text (UTF-16 on the wire, so any language survives). IronRDP
//! calls the backend from inside the session's processing, where nothing can be sent, so the
//! backend only notes what happened; the session loop then acts on the notes.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ironrdp::cliprdr::CliprdrClient;
use ironrdp::cliprdr::backend::CliprdrBackend;
use ironrdp::cliprdr::pdu::{
    ClipboardFormat, ClipboardFormatId, ClipboardGeneralCapabilityFlags, FileContentsRequest,
    FileContentsResponse, FormatDataRequest, FormatDataResponse, LockDataId, OwnedFormatDataResponse,
};
use ironrdp::svc::SvcMessage;

/// What the channel reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// The channel is up, or the server wants our list of formats: offer ours.
    Offer,
    /// The server copied something; `true` when it has text.
    Copied(bool),
    /// The server pastes our text.
    Wanted,
    /// The server's text arrived.
    Text(String),
}

/// The notes, shared by the backend and the session loop.
#[derive(Clone, Debug, Default)]
pub struct Notes(Arc<Mutex<VecDeque<Note>>>);

impl Notes {
    fn push(&self, note: Note) {
        if let Ok(mut notes) = self.0.lock() {
            notes.push_back(note);
        }
    }

    /// Takes every note so far.
    pub fn take(&self) -> Vec<Note> {
        self.0.lock().map(|mut notes| notes.drain(..).collect()).unwrap_or_default()
    }
}

/// The clipboard channel for a new connection.
pub fn channel(notes: &Notes) -> CliprdrClient {
    CliprdrClient::new(Box::new(Backend(notes.clone())))
}

/// What to send for a note, given the local clipboard's text; `None` when nothing goes out.
/// A server's text comes back through `Note::Text` for the caller to pass on.
pub fn answer(channel: &mut CliprdrClient, (note, local): (&Note, &str)) -> Option<Vec<SvcMessage>> {
    let messages = match note {
        Note::Offer => channel.initiate_copy(&offer(local)),
        Note::Copied(true) => channel.initiate_paste(ClipboardFormatId::CF_UNICODETEXT),
        Note::Wanted => channel.submit_format_data(OwnedFormatDataResponse::new_unicode_string(local)),
        Note::Copied(false) | Note::Text(_) => return None,
    };
    messages.ok().map(Into::into)
}

/// Our formats: text, when there is some.
fn offer(local: &str) -> Vec<ClipboardFormat> {
    if local.is_empty() { Vec::new() } else { vec![ClipboardFormat::new(ClipboardFormatId::CF_UNICODETEXT)] }
}

/// The backend IronRDP calls.
#[derive(Debug)]
struct Backend(Notes);

ironrdp::core::impl_as_any!(Backend);

impl CliprdrBackend for Backend {
    fn temporary_directory(&self) -> &str {
        ""
    }

    fn client_capabilities(&self) -> ClipboardGeneralCapabilityFlags {
        ClipboardGeneralCapabilityFlags::empty()
    }

    fn on_ready(&mut self) {
        self.0.push(Note::Offer);
    }

    fn on_request_format_list(&mut self) {
        self.0.push(Note::Offer);
    }

    fn on_process_negotiated_capabilities(&mut self, _: ClipboardGeneralCapabilityFlags) {}

    fn on_remote_copy(&mut self, formats: &[ClipboardFormat]) {
        let text = formats.iter().any(|format| format.id == ClipboardFormatId::CF_UNICODETEXT);
        self.0.push(Note::Copied(text));
    }

    fn on_format_data_request(&mut self, request: FormatDataRequest) {
        if request.format == ClipboardFormatId::CF_UNICODETEXT {
            self.0.push(Note::Wanted);
        }
    }

    fn on_format_data_response(&mut self, response: FormatDataResponse<'_>) {
        if let Ok(text) = response.to_unicode_string() {
            self.0.push(Note::Text(text));
        }
    }

    fn on_file_contents_request(&mut self, _: FileContentsRequest) {}

    fn on_file_contents_response(&mut self, _: FileContentsResponse<'_>) {}

    fn on_lock(&mut self, _: LockDataId) {}

    fn on_unlock(&mut self, _: LockDataId) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backend_only_takes_notes() {
        let notes = Notes::default();
        let mut backend = Backend(notes.clone());
        backend.on_ready();
        backend.on_remote_copy(&[ClipboardFormat::new(ClipboardFormatId::CF_UNICODETEXT)]);
        backend.on_remote_copy(&[]);
        backend.on_format_data_response(FormatDataResponse::new_unicode_string("café"));
        let expected = [Note::Offer, Note::Copied(true), Note::Copied(false), Note::Text("café".into())];
        assert_eq!(notes.take(), expected);
        assert!(notes.take().is_empty());
    }

    #[test]
    fn only_text_is_offered() {
        assert!(offer("").is_empty());
        assert_eq!(offer("x")[0].id, ClipboardFormatId::CF_UNICODETEXT);
    }
}

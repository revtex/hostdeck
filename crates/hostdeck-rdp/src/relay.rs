//! The running session: frames from the server go through IronRDP's session stage into the
//! picture and out to the window as screen updates; the window's keys and pointer go back as
//! fast-path input; the clipboard channel's notes are acted on after each frame.

use std::io;

use hostdeck_session::desktop::{Input, Rect, Update};
use hostdeck_session::{Command, Event, Events, Remote};
use ironrdp::cliprdr::CliprdrClient;
use ironrdp::connector::ConnectionResult;
use ironrdp::connector::connection_activation::ConnectionActivationFactory;
use ironrdp::graphics::image_processing::PixelFormat;
use ironrdp::input::Database;
use ironrdp::pdu::Action;
use ironrdp::session::image::DecodedImage;
use ironrdp::session::{ActiveStage, ActiveStageBuilder, ActiveStageOutput, SessionResult};
use ironrdp::svc::SvcProcessorMessages;
use ironrdp_tokio::FramedWrite;
use ironrdp_tokio::bytes::BytesMut;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::Sendable;
use crate::clipboard::{self, Note, Notes};
use crate::convert;
use crate::login::{Connected, Framed};
use crate::reactivate::{self, Reactivated};

/// The session's state.
struct Running {
    stage: ActiveStage,
    image: DecodedImage,
    input: Database,
    /// The pointer buttons the server last heard were down.
    buttons: u8,
    /// The local clipboard's text, offered to the server.
    local: String,
    notes: Notes,
    view_only: bool,
    /// Makes the activation sequence again when the server restarts it.
    factory: ConnectionActivationFactory,
    /// The server asked to restart the activation.
    deactivated: bool,
}

/// What a step needs done next.
enum Next {
    Send(Vec<Vec<u8>>),
    /// Send these, then follow the server through the restarted activation.
    Reactivate(Vec<Vec<u8>>),
    /// The session is over: `Ok` when the user closed it.
    End(Result<(), String>),
}

/// Runs the session until either side ends it.
pub async fn relay(
    connected: Connected,
    (remote, notes, view_only): (&mut Remote, Notes, bool),
) -> Result<(), String> {
    let Connected { mut framed, result } = connected;
    let mut running = Running::new(result, (notes, view_only));
    running.sized(&remote.events);
    loop {
        let next = match wait(&mut framed, &mut remote.commands).await {
            Step::Server(Ok((action, frame))) => running.server((action, &frame), (&framed, &remote.events)),
            Step::Server(Err(e)) => Next::End(Err(format!("the connection broke: {e}"))),
            Step::Window(command) => running.window(command),
        };
        match next {
            Next::Send(frames) => send(&mut framed, frames).await?,
            Next::Reactivate(frames) => {
                send(&mut framed, frames).await?;
                let reactivated = reactivate::reactivate(&mut framed, &running.factory).await?;
                running.reactivated(reactivated, &remote.events)?;
            }
            Next::End(Ok(())) => return close(&mut framed, running.goodbye()).await,
            Next::End(ended) => return ended,
        }
    }
}

/// The server's next frame, or the window's next command.
enum Step {
    Server(io::Result<(Action, BytesMut)>),
    Window(Option<Command>),
}

/// Waits for whichever comes first. IronRDP's reads and writes are boxed as futures that can
/// move between threads, for rustc's sake (see `Sendable`).
async fn wait(framed: &mut Framed, commands: &mut UnboundedReceiver<Command>) -> Step {
    let read: Sendable<'_, io::Result<(Action, BytesMut)>> = Box::pin(framed.read_pdu());
    tokio::select! {
        frame = read => Step::Server(frame),
        command = commands.recv() => Step::Window(command),
    }
}

async fn send(framed: &mut Framed, frames: Vec<Vec<u8>>) -> Result<(), String> {
    for frame in frames {
        let write: Sendable<'_, io::Result<()>> = Box::pin(framed.write_all(&frame));
        write.await.map_err(|e| format!("the connection broke: {e}"))?;
    }
    Ok(())
}

/// Tells the server goodbye.
async fn close(framed: &mut Framed, goodbye: Vec<Vec<u8>>) -> Result<(), String> {
    let _ = send(framed, goodbye).await;
    Ok(())
}

impl Running {
    fn new(result: ConnectionResult, (notes, view_only): (Notes, bool)) -> Running {
        let size = result.desktop_size;
        let image = DecodedImage::new(PixelFormat::BgrX32, size.width, size.height);
        let stage = ActiveStageBuilder {
            static_channels: result.static_channels,
            user_channel_id: result.user_channel_id,
            io_channel_id: result.io_channel_id,
            message_channel_id: result.message_channel_id,
            share_id: result.share_id,
            compression_type: result.compression_type,
            enable_server_pointer: result.enable_server_pointer,
            pointer_software_rendering: result.pointer_software_rendering,
        }
        .build();
        let (input, factory) = (Database::new(), result.activation_factory);
        let (buttons, local, deactivated) = (0, String::new(), false);
        Running { stage, image, input, buttons, local, notes, view_only, factory, deactivated }
    }

    /// Tells the window the desktop's size.
    fn sized(&self, events: &Events) {
        let (width, height) = (self.image.width(), self.image.height());
        events.send(Event::Desktop(Update::Size { width, height }));
    }

    /// Goes on after the server restarted the activation, perhaps with a new size.
    fn reactivated(&mut self, agreed: Reactivated, events: &Events) -> Result<(), String> {
        self.deactivated = false;
        self.image = DecodedImage::new(PixelFormat::BgrX32, agreed.size.width, agreed.size.height);
        let (io, user, share) = (agreed.io_channel_id, agreed.user_channel_id, agreed.share_id);
        let pointer = (agreed.enable_server_pointer, agreed.pointer_software_rendering);
        if !self.stage.reactivate(io, user, share, pointer.0, pointer.1, agreed.chunk_size) {
            return Err("the server restarted the session with settings Hostdeck can't use".into());
        }
        self.sized(events);
        Ok(())
    }

    /// The frames that tell the server goodbye.
    fn goodbye(&self) -> Vec<Vec<u8>> {
        self.stage.graceful_shutdown().map(frames).unwrap_or_default()
    }

    /// A frame from the server.
    fn server(&mut self, (action, frame): (Action, &[u8]), (framed, events): (&Framed, &Events)) -> Next {
        let outputs = self.stage.process(&mut self.image, action, frame, framed.last_read_at());
        let outputs = match outputs {
            Ok(outputs) => outputs,
            Err(e) => return Next::End(Err(format!("the server sent something Hostdeck can't read: {e}"))),
        };
        let mut frames = Vec::new();
        for output in outputs {
            if let Some(ended) = self.output(output, (&mut frames, events)) {
                return Next::End(Err(ended));
            }
        }
        frames.extend(self.clipboard(events));
        if self.deactivated { Next::Reactivate(frames) } else { Next::Send(frames) }
    }

    /// Acts on one output; returns why the session ended, if it did.
    fn output(
        &mut self,
        output: ActiveStageOutput,
        (frames, events): (&mut Vec<Vec<u8>>, &Events),
    ) -> Option<String> {
        let update = match output {
            ActiveStageOutput::ResponseFrame(frame) => {
                frames.push(frame);
                None
            }
            ActiveStageOutput::GraphicsUpdate(area) => convert::pixels(&self.image, &area),
            ActiveStageOutput::PointerDefault => Some(Update::DefaultCursor),
            ActiveStageOutput::PointerHidden => {
                Some(Update::Cursor { rect: Rect::default(), data: Vec::new() })
            }
            ActiveStageOutput::PointerBitmap(pointer) => Some(convert::pointer(&pointer)),
            ActiveStageOutput::Terminate(reason) => return Some(format!("the session ended ({reason})")),
            ActiveStageOutput::DeactivateAll => {
                self.deactivated = true;
                None
            }
            _ => None,
        };
        update.into_iter().for_each(|update| events.send(Event::Desktop(update)));
        None
    }

    /// Acts on the clipboard channel's notes: the server's text goes to the window, the rest
    /// is answered.
    fn clipboard(&mut self, events: &Events) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        for note in self.notes.take() {
            match note {
                Note::Text(text) => events.send(Event::Desktop(Update::Clipboard(text))),
                note => frames.extend(self.answer(&note)),
            }
        }
        frames
    }

    /// The frame that answers a clipboard note, if any.
    fn answer(&mut self, note: &Note) -> Option<Vec<u8>> {
        let channel = self.stage.get_svc_processor_mut::<CliprdrClient>()?;
        let messages = clipboard::answer(channel, (note, &self.local))?;
        self.stage.process_svc_processor_messages(SvcProcessorMessages::<CliprdrClient>::new(messages)).ok()
    }

    /// A command from the window.
    fn window(&mut self, command: Option<Command>) -> Next {
        match command {
            Some(Command::Desktop(Input::Clipboard(text))) => {
                self.local = text;
                Next::Send(self.answer(&Note::Offer).into_iter().collect())
            }
            Some(Command::Desktop(_)) if self.view_only => Next::Send(Vec::new()),
            Some(Command::Desktop(input)) => {
                self.input(&input).map_or_else(|e| Next::End(Err(e.to_string())), Next::Send)
            }
            Some(Command::Close) | None => Next::End(Ok(())),
            Some(_) => Next::Send(Vec::new()),
        }
    }

    /// Keys and pointer as fast-path input frames.
    fn input(&mut self, input: &Input) -> SessionResult<Vec<Vec<u8>>> {
        let events = self.input.apply(convert::operations(input, &mut self.buttons));
        Ok(frames(self.stage.process_fastpath_input(&mut self.image, &events)?))
    }
}

/// The frames to send among `outputs`.
fn frames(outputs: Vec<ActiveStageOutput>) -> Vec<Vec<u8>> {
    let frame = |output| match output {
        ActiveStageOutput::ResponseFrame(frame) => Some(frame),
        _ => None,
    };
    outputs.into_iter().filter_map(frame).collect()
}

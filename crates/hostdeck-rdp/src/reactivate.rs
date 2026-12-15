//! Following the server through a deactivation-reactivation sequence: it sends one to change
//! the desktop's size (to its own screen's, for one, when it can't take the size asked for),
//! and on some changes of the logged-in user. The activation runs again on the same
//! connection; the session then goes on with what was agreed.

use ironrdp::connector::connection_activation::{
    ConnectionActivationFactory, ConnectionActivationSequence, ConnectionActivationState,
};
use ironrdp::connector::{ConnectorResult, DesktopSize, Written};
use ironrdp::core::WriteBuf;
use ironrdp_tokio::FramedWrite;

use crate::Sendable;
use crate::login::Framed;

/// What the activation agreed.
pub struct Reactivated {
    pub size: DesktopSize,
    pub io_channel_id: u16,
    pub user_channel_id: u16,
    pub share_id: u32,
    pub enable_server_pointer: bool,
    pub pointer_software_rendering: bool,
    pub chunk_size: usize,
}

/// Runs the activation again, until it is finalized.
pub async fn reactivate(
    framed: &mut Framed,
    factory: &ConnectionActivationFactory,
) -> Result<Reactivated, String> {
    let mut activation = factory.create();
    let mut buf = WriteBuf::new();
    loop {
        let step: Sendable<'_, ConnectorResult<Written>> =
            Box::pin(ironrdp_tokio::single_sequence_step_read(framed, &mut activation, &mut buf));
        let written =
            step.await.map_err(|e| format!("the server's session restart failed: {}", e.report()))?;
        if written.size().is_some() {
            let write: Sendable<'_, std::io::Result<()>> = Box::pin(framed.write_all(buf.filled()));
            write.await.map_err(|e| format!("the connection broke: {e}"))?;
        }
        if let Some(done) = finalized(&activation)? {
            return Ok(done);
        }
    }
}

/// What was agreed, once the activation is finalized.
fn finalized(activation: &ConnectionActivationSequence) -> Result<Option<Reactivated>, String> {
    match activation.connection_activation_state() {
        ConnectionActivationState::Finalized {
            desktop_size,
            share_id,
            static_channel_chunk_size,
            enable_server_pointer,
            pointer_software_rendering,
            ..
        } => Ok(Some(Reactivated {
            size: desktop_size,
            io_channel_id: activation.io_channel_id(),
            user_channel_id: activation.user_channel_id(),
            share_id,
            enable_server_pointer,
            pointer_software_rendering,
            chunk_size: static_channel_chunk_size,
        })),
        ConnectionActivationState::Redirected { .. } => {
            Err("the server sent the session to another server, which Hostdeck can't follow yet".into())
        }
        _ => Ok(None),
    }
}

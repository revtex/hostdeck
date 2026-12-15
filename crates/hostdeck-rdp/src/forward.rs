//! A relay on this computer for FreeRDP: a port on 127.0.0.1 whose connections go on to the
//! server through the same route a tab would use (directly, through a proxy, or through SSH
//! jump hosts). It stops taking connections when dropped.

use std::net::Ipv4Addr;
use std::sync::Arc;

use hostdeck_session::{Connect, Events};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::AbortHandle;

/// A running relay.
pub struct Forward {
    pub port: u16,
    task: AbortHandle,
}

impl Drop for Forward {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Opens the relay.
pub async fn open(connect: Arc<Connect>, events: Events) -> Result<Forward, String> {
    let failed = |e: std::io::Error| format!("Hostdeck couldn't open a local port for FreeRDP: {e}");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.map_err(failed)?;
    let port = listener.local_addr().map_err(failed)?.port();
    let task = tokio::spawn(accept(listener, (connect, events))).abort_handle();
    Ok(Forward { port, task })
}

async fn accept(listener: TcpListener, (connect, events): (Arc<Connect>, Events)) {
    while let Ok((local, _)) = listener.accept().await {
        tokio::spawn(pass(local, (connect.clone(), events.clone())));
    }
}

/// Passes one connection on until either side closes it.
async fn pass(mut local: TcpStream, (connect, events): (Arc<Connect>, Events)) {
    match connect(events.clone()).await {
        Ok(mut remote) => {
            let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
        }
        Err(why) => events.status(format!("FreeRDP's connection failed: {why}")),
    }
}

//! The `russh` client handler. Only the trait's callbacks live here, each handing straight off
//! to `HostCheck` in `host_keys.rs`. Their signatures are fixed by russh, which is why this one
//! file is left out of the parameter-count check (`scripts/quality-exclude.txt`).

use russh::Channel;
use russh::client::{self, ChannelOpenHandle, Msg};
use russh::keys::PublicKeyOrCertificate;

use crate::error::Failure;
use crate::host_keys::HostCheck;
use crate::incoming::Incoming;

impl client::Handler for HostCheck {
    type Error = Failure;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Failure> {
        self.check_key(key).await
    }

    async fn auth_banner(&mut self, banner: &str, _: &mut client::Session) -> Result<(), Failure> {
        self.banner(banner);
        Ok(())
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        _: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: ChannelOpenHandle,
        _: &mut client::Session,
    ) -> Result<(), Failure> {
        self.pass(Incoming::Forwarded { channel, port }, reply).await
    }

    async fn server_channel_open_x11(
        &mut self,
        channel: Channel<Msg>,
        _: &str,
        _: u32,
        reply: ChannelOpenHandle,
        _: &mut client::Session,
    ) -> Result<(), Failure> {
        self.pass(Incoming::X11(channel), reply).await
    }

    async fn server_channel_open_agent_forward(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut client::Session,
    ) -> Result<(), Failure> {
        self.pass(Incoming::Agent(channel), reply).await
    }
}

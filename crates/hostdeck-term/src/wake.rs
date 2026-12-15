//! Wake-on-LAN on the network: sending the magic packet, and watching for the woken computer's
//! port to accept connections.

use std::net::UdpSocket;
use std::time::Duration;

use hostdeck_core::wake::WakePlan;
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout};

/// How long one connection attempt may take while waiting.
const ATTEMPT: Duration = Duration::from_secs(2);

/// Sends the plan's packet to its broadcast address.
pub fn send(plan: &WakePlan) -> Result<(), String> {
    let failed =
        |e: std::io::Error| format!("the Wake-on-LAN packet couldn\u{2019}t be sent: {}", crate::explain(&e));
    let socket = UdpSocket::bind(("0.0.0.0", 0)).map_err(failed)?;
    socket.set_broadcast(true).map_err(failed)?;
    let (address, port) = &plan.broadcast;
    socket.send_to(&plan.packet, (address.as_str(), *port)).map_err(failed)?;
    Ok(())
}

/// Whether `host:port` accepts a connection within `within`, trying every two seconds.
pub async fn answers((host, port): (&str, u16), within: Duration) -> bool {
    let end = Instant::now() + within;
    loop {
        if let Ok(Ok(_)) = timeout(ATTEMPT, TcpStream::connect((host, port))).await {
            return true;
        }
        if Instant::now() + ATTEMPT > end {
            return false;
        }
        sleep(ATTEMPT).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostdeck_core::wake;

    #[test]
    fn the_packet_arrives() {
        let listener = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let settings = hostdeck_core::model::Settings {
            wake_mac: Some("00:11:22:33:44:55".into()),
            wake_broadcast: Some(format!("127.0.0.1:{port}")),
            ..Default::default()
        };
        let plan = wake::plan(hostdeck_core::model::Protocol::Ssh, &settings).unwrap().unwrap();
        send(&plan).unwrap();
        let mut got = [0u8; 200];
        let n = listener.recv(&mut got).unwrap();
        assert_eq!(&got[..n], plan.packet.as_slice());
    }

    #[tokio::test]
    async fn an_open_port_answers_and_a_closed_one_does_not() {
        let open = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = open.local_addr().unwrap().port();
        assert!(answers(("127.0.0.1", port), Duration::ZERO).await);
        drop(open);
        assert!(!answers(("127.0.0.1", port), Duration::ZERO).await);
    }
}

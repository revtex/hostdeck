//! A serial terminal: the port opened with the plan's line settings, a reader thread sending
//! what arrives to the window, and typed keys written out. Serial I/O blocks, so this runs on
//! the runtime's blocking threads, never on the window's.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hostdeck_core::term_plan::{Flow, Parity, SerialPlan};
use hostdeck_session::{Command, Event, Events, Remote};
use serialport::SerialPort;

/// How long a read waits before checking whether the session was stopped.
const READ_WAIT: Duration = Duration::from_millis(100);

/// Device name prefixes worth offering: USB adapters, USB modems, board UARTs, Bluetooth.
const PORT_PREFIXES: [&str; 4] = ["ttyUSB", "ttyACM", "ttyAMA", "rfcomm"];

/// Opens the port and relays until the end. Blocks; run it on a blocking thread.
pub fn run(plan: &SerialPlan, mut remote: Remote) {
    remote.events.status(format!("Opening {} at {} bits per second\u{2026}", plan.device, plan.baud));
    let (port, reader) = match open(plan).and_then(|p| clone(&*p, &plan.device).map(|r| (p, r))) {
        Ok(ports) => ports,
        Err(why) => return remote.events.send(Event::Closed(Some(why))),
    };
    remote.events.send(Event::Connected);
    let end = End { stopped: Arc::new(AtomicBool::new(false)), events: remote.events.clone() };
    let reading = end.clone();
    std::thread::spawn(move || read_loop(reader, &reading));
    write_loop(port, (&mut remote, &end));
}

/// Ends the session once, whichever side notices first.
#[derive(Clone)]
struct End {
    stopped: Arc<AtomicBool>,
    events: Events,
}

impl End {
    fn finish(&self, reason: Option<String>) {
        if !self.stopped.swap(true, Ordering::Relaxed) {
            self.events.send(Event::Closed(reason));
        }
    }

    fn is_finished(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }
}

fn open(plan: &SerialPlan) -> Result<Box<dyn SerialPort>, String> {
    let builder = serialport::new(&plan.device, plan.baud)
        .data_bits(data_bits(plan.data_bits))
        .parity(parity(plan.parity))
        .stop_bits(if plan.stop_bits == 2 { serialport::StopBits::Two } else { serialport::StopBits::One })
        .flow_control(flow(plan.flow))
        .timeout(READ_WAIT);
    builder.open().map_err(|e| why_not(&plan.device, &e))
}

fn clone(port: &dyn SerialPort, device: &str) -> Result<Box<dyn SerialPort>, String> {
    port.try_clone().map_err(|e| why_not(device, &e))
}

fn read_loop(mut port: Box<dyn SerialPort>, end: &End) {
    let mut buffer = [0u8; 4096];
    while !end.is_finished() {
        match port.read(&mut buffer) {
            Ok(0) => {}
            Ok(n) => end.events.send(Event::Output(buffer[..n].to_vec())),
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => end.finish(Some("the device stopped answering (was it unplugged?)".into())),
        }
    }
}

fn write_loop(mut port: Box<dyn SerialPort>, (remote, end): (&mut Remote, &End)) {
    while let Some(command) = remote.commands.blocking_recv() {
        match command {
            Command::Input(bytes) => {
                if port.write_all(&bytes).is_err() {
                    return end.finish(Some("writing to the device failed (was it unplugged?)".into()));
                }
            }
            Command::Resize { .. } | Command::Desktop(_) => {}
            Command::Close => break,
        }
    }
    end.finish(None);
}

/// Why the port couldn't be opened, with what to do about it.
fn why_not(device: &str, error: &serialport::Error) -> String {
    use std::io::ErrorKind;
    match error.kind() {
        serialport::ErrorKind::NoDevice | serialport::ErrorKind::Io(ErrorKind::NotFound) => {
            format!("there is no device {device} (is it plugged in?)")
        }
        serialport::ErrorKind::Io(ErrorKind::PermissionDenied) => format!(
            "you may not use {device}: add yourself to the group that owns it (often uucp or dialout) and log in again"
        ),
        _ if error.to_string().contains("busy") => format!("{device} is open in another program"),
        _ => format!("{device}: {error}"),
    }
}

fn data_bits(bits: u8) -> serialport::DataBits {
    match bits {
        5 => serialport::DataBits::Five,
        6 => serialport::DataBits::Six,
        7 => serialport::DataBits::Seven,
        _ => serialport::DataBits::Eight,
    }
}

fn parity(parity: Parity) -> serialport::Parity {
    match parity {
        Parity::None => serialport::Parity::None,
        Parity::Even => serialport::Parity::Even,
        Parity::Odd => serialport::Parity::Odd,
    }
}

fn flow(flow: Flow) -> serialport::FlowControl {
    match flow {
        Flow::None => serialport::FlowControl::None,
        Flow::Hardware => serialport::FlowControl::Hardware,
        Flow::Software => serialport::FlowControl::Software,
    }
}

/// Serial devices on this computer: stable names from `/dev/serial/by-id` first, then the
/// usual device names.
pub fn ports() -> Vec<String> {
    let listed = |dir: &str| -> Vec<String> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let mut names: Vec<String> = entries.map(|e| e.path().display().to_string()).collect();
        names.sort();
        names
    };
    let mut found = listed("/dev/serial/by-id");
    let wanted = |path: &String| {
        path.rsplit('/').next().is_some_and(|name| PORT_PREFIXES.iter().any(|p| name.starts_with(p)))
    };
    found.extend(listed("/dev").into_iter().filter(wanted));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_device_is_explained() {
        let plan = SerialPlan {
            device: "/dev/hostdeck-no-such-port".into(),
            baud: 9600,
            data_bits: 8,
            parity: Parity::None,
            stop_bits: 1,
            flow: Flow::None,
            reconnect: false,
        };
        let (mut session, remote) = hostdeck_session::pair();
        run(&plan, remote);
        let mut reason = None;
        while let Ok(event) = session.events.try_recv() {
            if let Event::Closed(why) = event {
                reason = why;
            }
        }
        assert!(reason.unwrap().contains("there is no device"));
    }

    #[test]
    fn line_settings_map_across() {
        assert_eq!(data_bits(7), serialport::DataBits::Seven);
        assert_eq!(parity(Parity::Odd), serialport::Parity::Odd);
        assert_eq!(flow(Flow::Software), serialport::FlowControl::Software);
        assert!(ports().iter().all(|p| p.starts_with("/dev/")));
    }
}

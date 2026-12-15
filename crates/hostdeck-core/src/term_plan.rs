//! What a Telnet or serial terminal has to do, worked out before anything is opened: the
//! address, or the device and its line settings.

use crate::model::Settings;

/// Bits per second when a serial connection doesn't say.
pub const DEFAULT_BAUD: u32 = 115_200;

/// Everything needed to open a Telnet terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelnetPlan {
    pub host: String,
    pub port: u16,
    pub reconnect: bool,
}

/// Parity of a serial line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parity {
    None,
    Even,
    Odd,
}

/// Flow control of a serial line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    None,
    /// RTS/CTS.
    Hardware,
    /// XON/XOFF.
    Software,
}

/// The flow-control choices: the saved word and the label people see, in menu order.
pub const FLOW_CHOICES: [(&str, &str); 3] =
    [("none", "None"), ("hardware", "Hardware (RTS/CTS)"), ("software", "Software (XON/XOFF)")];

/// Everything needed to open a serial terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerialPlan {
    /// The device, such as `/dev/ttyUSB0`.
    pub device: String,
    pub baud: u32,
    pub data_bits: u8,
    pub parity: Parity,
    pub stop_bits: u8,
    pub flow: Flow,
    pub reconnect: bool,
}

/// The Telnet plan for a connection called `name`, or what is missing.
pub fn telnet(name: &str, settings: &Settings) -> Result<TelnetPlan, String> {
    Ok(TelnetPlan {
        host: host(name, settings)?,
        port: settings.port.unwrap_or(23),
        reconnect: settings.reconnect.unwrap_or(false),
    })
}

/// The serial plan for a connection called `name`, or what is wrong. The device is the
/// connection's host.
pub fn serial(name: &str, settings: &Settings) -> Result<SerialPlan, String> {
    let (data_bits, parity, stop_bits) = format(settings.serial_format.as_deref().unwrap_or("8N1"))?;
    let baud = settings.baud.unwrap_or(DEFAULT_BAUD);
    if baud == 0 {
        return Err("The speed must be more than 0 bits per second".into());
    }
    Ok(SerialPlan {
        device: host(name, settings)?,
        baud,
        data_bits,
        parity,
        stop_bits,
        flow: flow(settings.flow_control.as_deref().unwrap_or("none"))?,
        reconnect: settings.reconnect.unwrap_or(false),
    })
}

fn host(name: &str, settings: &Settings) -> Result<String, String> {
    let host = settings.host.as_deref().map(str::trim).filter(|h| !h.is_empty());
    host.map(String::from).ok_or_else(|| format!("\u{201c}{name}\u{201d} has no host or device"))
}

/// `8N1` and the like: data bits (5–8), parity (N, E or O) and stop bits (1 or 2).
pub fn format(text: &str) -> Result<(u8, Parity, u8), String> {
    let wrong = || format!("\u{201c}{text}\u{201d} isn't a line format such as 8N1 or 7E2");
    let [data, parity, stop] = text.trim().as_bytes() else { return Err(wrong()) };
    let parity = match parity.to_ascii_uppercase() {
        b'N' => Parity::None,
        b'E' => Parity::Even,
        b'O' => Parity::Odd,
        _ => return Err(wrong()),
    };
    match (data, stop) {
        (b'5'..=b'8', b'1'..=b'2') => Ok((data - b'0', parity, stop - b'0')),
        _ => Err(wrong()),
    }
}

/// A saved flow-control word.
pub fn flow(text: &str) -> Result<Flow, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "" | "none" => Ok(Flow::None),
        "hardware" | "rtscts" => Ok(Flow::Hardware),
        "software" | "xonxoff" => Ok(Flow::Software),
        _ => Err(format!("\u{201c}{text}\u{201d} isn't a flow control (none, hardware or software)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_host(host: &str) -> Settings {
        Settings { host: Some(host.into()), ..Settings::default() }
    }

    #[test]
    fn telnet_needs_a_host_and_defaults_its_port() {
        let plan = telnet("box", &with_host("router")).unwrap();
        assert_eq!((plan.host.as_str(), plan.port, plan.reconnect), ("router", 23, false));
        assert!(telnet("box", &Settings::default()).unwrap_err().contains("no host"));
    }

    #[test]
    fn serial_defaults_to_115200_8n1() {
        let plan = serial("console", &with_host("/dev/ttyUSB0")).unwrap();
        assert_eq!((plan.baud, plan.data_bits, plan.parity, plan.stop_bits), (115_200, 8, Parity::None, 1));
        assert_eq!(plan.flow, Flow::None);
        let own = Settings {
            baud: Some(9600),
            serial_format: Some("7e2".into()),
            flow_control: Some("hardware".into()),
            ..with_host("/dev/ttyS0")
        };
        let plan = serial("console", &own).unwrap();
        assert_eq!((plan.baud, plan.data_bits, plan.parity, plan.stop_bits), (9600, 7, Parity::Even, 2));
        assert_eq!(plan.flow, Flow::Hardware);
    }

    #[test]
    fn bad_serial_settings_are_explained() {
        assert!(format("9N1").is_err() && format("8X1").is_err() && format("8N3").is_err());
        assert!(format("8N").is_err());
        assert_eq!(format(" 5o1 "), Ok((5, Parity::Odd, 1)));
        assert!(flow("sideways").unwrap_err().contains("flow control"));
        assert_eq!(flow("XonXoff"), Ok(Flow::Software));
        let zero = Settings { baud: Some(0), ..with_host("/dev/ttyS0") };
        assert!(serial("c", &zero).is_err());
        assert!(serial("c", &Settings::default()).unwrap_err().contains("no host or device"));
    }
}

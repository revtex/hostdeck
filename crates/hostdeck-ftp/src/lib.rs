//! Hostdeck FTP: the file browser's FTP and FTPS session (`suppaftp` on tokio, TLS by rustls
//! with the system's trusted certificates). Logging in asks for the password through the same
//! [`hostdeck_session`] questions SSH uses, so saved passwords and Save in Keyring work alike.

mod connect;
mod files;

pub use connect::open;
pub use files::Files;

use suppaftp::FtpError;

/// An FTP error in words a person can act on.
fn describe(error: &FtpError) -> String {
    match error {
        FtpError::UnexpectedResponse(response) => {
            let text = String::from_utf8_lossy(&response.body).trim().to_string();
            if text.is_empty() { format!("the server refused ({:?})", response.status) } else { text }
        }
        FtpError::ConnectionError(io) => io_problem(io),
        FtpError::SecureError(text) if text.contains("UnknownIssuer") || text.contains("certificate") => {
            format!("the server's certificate isn't trusted by this computer ({text})")
        }
        FtpError::SecureError(text) => format!("encryption failed: {text}"),
        other => other.to_string(),
    }
}

fn io_problem(error: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    let plain = match error.kind() {
        ConnectionRefused => "nothing is accepting connections on that port",
        TimedOut => "the server didn't answer in time",
        HostUnreachable | NetworkUnreachable => "the server can't be reached from this network",
        ConnectionReset | BrokenPipe | UnexpectedEof => "the server closed the connection",
        _ => return error.to_string(),
    };
    plain.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_read_well() {
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert_eq!(
            describe(&FtpError::ConnectionError(refused)),
            "nothing is accepting connections on that port"
        );
        let tls = FtpError::SecureError("invalid peer certificate: UnknownIssuer".into());
        assert!(describe(&tls).starts_with("the server's certificate isn't trusted"));
        let response = suppaftp::types::Response {
            status: suppaftp::Status::FileUnavailable,
            body: b"550 No such file\r\n".to_vec(),
        };
        assert_eq!(describe(&FtpError::UnexpectedResponse(response)), "550 No such file");
    }
}

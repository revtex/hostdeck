//! One error type for a whole connection: a message for people.

/// What went wrong, worded for the person at the terminal.
#[derive(Debug)]
pub struct Failure(pub String);

impl Failure {
    /// The same failure, saying which server it happened on.
    pub fn on(self, who: &str) -> Failure {
        Failure(format!("{who}: {}", self.0))
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Failure {
        Failure(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Failure {
        Failure(message.to_string())
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Failure {
        use std::io::ErrorKind::*;
        let plain = match error.kind() {
            ConnectionRefused => "nothing is accepting connections on that port",
            TimedOut => "the server didn't answer in time",
            HostUnreachable | NetworkUnreachable => "the server can't be reached from this network",
            _ => return Failure(error.to_string()),
        };
        Failure(plain.into())
    }
}

impl From<russh::Error> for Failure {
    fn from(error: russh::Error) -> Failure {
        match error {
            russh::Error::Disconnect => Failure("the server closed the connection".into()),
            russh::Error::ConnectionTimeout => Failure("the server stopped answering".into()),
            other => Failure(other.to_string()),
        }
    }
}

impl From<russh_sftp::client::error::Error> for Failure {
    fn from(error: russh_sftp::client::error::Error) -> Failure {
        match error {
            russh_sftp::client::error::Error::Status(status) if !status.error_message.is_empty() => {
                Failure(status.error_message)
            }
            other => Failure(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_say_where() {
        assert_eq!(Failure::from("refused").on("web-1").0, "web-1: refused");
        assert_eq!(Failure::from(russh::Error::Disconnect).0, "the server closed the connection");
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert_eq!(Failure::from(refused).0, "nothing is accepting connections on that port");
    }
}

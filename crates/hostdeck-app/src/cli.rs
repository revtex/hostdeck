//! The command line: each command by name, parse errors as messages (exit code 2).

use hostdeck_core::naming::COMMAND;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Run,
    Help,
}

pub fn usage() -> String {
    format!("Usage: {COMMAND} [COMMAND]\n\nCommands:\n  (none)  start\n  help    show this text")
}

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        None => Ok(Command::Run),
        Some("help" | "--help" | "-h") => Ok(Command::Help),
        Some(other) => Err(format!("unknown command: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Command, String> {
        parse(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn commands() {
        assert_eq!(p(""), Ok(Command::Run));
        assert_eq!(p("--help"), Ok(Command::Help));
        assert!(p("bogus").is_err());
    }
}

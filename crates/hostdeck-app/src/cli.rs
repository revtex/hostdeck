//! The command line: each command by name, parse errors as messages (exit code 2).

use hostdeck_core::naming::COMMAND;

use hostdeck_ui::Open;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Run,
    Connect(Open),
    Help,
    Version,
}

pub fn usage() -> String {
    format!(
        "Usage: {COMMAND} [COMMAND]\n\nCommands:\n  (none)                         start\n  \
         connect NAME [--macro MACRO]   open a saved connection (its name, or Folder/Name),\n  \
         {:31}and type a saved macro once it is up\n  \
         version                        show the version\n  help                           show this text",
        ""
    )
}

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        None => Ok(Command::Run),
        Some("connect") => connect(&args[1..]).map(Command::Connect),
        Some("help" | "--help" | "-h") => Ok(Command::Help),
        Some("version" | "--version" | "-V") => Ok(Command::Version),
        Some(other) => Err(format!("unknown command: {other}")),
    }
}

fn connect(args: &[String]) -> Result<Open, String> {
    match args {
        [name] => Ok(Open { connection: name.clone(), macro_name: None }),
        [name, flag, m] if flag == "--macro" => {
            Ok(Open { connection: name.clone(), macro_name: Some(m.clone()) })
        }
        [] => Err("connect needs the name of a saved connection".into()),
        _ => Err("connect takes a name and, optionally, --macro and a macro\u{2019}s name".into()),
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
        assert_eq!(p("--version"), Ok(Command::Version));
        assert!(p("bogus").is_err());
        let open = Open { connection: "web".into(), macro_name: Some("deploy".into()) };
        assert_eq!(p("connect web --macro deploy"), Ok(Command::Connect(open)));
        assert!(matches!(p("connect lab/pi"), Ok(Command::Connect(Open { macro_name: None, .. }))));
        assert!(p("connect").is_err() && p("connect a b").is_err());
    }
}

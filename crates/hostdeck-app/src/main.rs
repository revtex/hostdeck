//! Hostdeck: the entry point. Parses the command line and hands each command to the code
//! that runs it. Keep this file thin: logic belongs in the library crates.

mod cli;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args) {
        Ok(cli::Command::Help) => {
            println!("{}", cli::usage());
            ExitCode::SUCCESS
        }
        Ok(cli::Command::Run) => hostdeck_ui::run(None),
        Ok(cli::Command::Connect(open)) => hostdeck_ui::run(Some(open)),
        Err(e) => {
            eprintln!("{}: {e}\n\n{}", hostdeck_core::naming::COMMAND, cli::usage());
            ExitCode::from(2)
        }
    }
}

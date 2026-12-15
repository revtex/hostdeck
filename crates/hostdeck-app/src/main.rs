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
        Ok(cli::Command::Run) => run(),
        Err(e) => {
            eprintln!("{}: {e}\n\n{}", hostdeck_core::naming::COMMAND, cli::usage());
            ExitCode::from(2)
        }
    }
}

fn run() -> ExitCode {
    let naming = (hostdeck_core::naming::DISPLAY_NAME, hostdeck_core::naming::app_id());
    println!("{} ({})", naming.0, naming.1);
    ExitCode::SUCCESS
}

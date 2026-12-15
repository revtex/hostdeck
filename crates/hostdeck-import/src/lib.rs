//! Hostdeck import: parsers that turn other tools' files into connections. They take the
//! file's text and return connections without ids (the store gives them ids). No I/O here.

pub mod ssh_config;

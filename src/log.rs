//! Messages for whoever started the app from a terminal, or the journal.

use std::fmt::Display;
use std::io::Write;

/// Writes a message to stderr. Unlike `eprintln!` it does not panic when the
/// terminal is gone, which the tray process is meant to outlive.
pub fn log(message: impl Display) {
    let _ = writeln!(std::io::stderr(), "fw-fanctrl-gui: {message}");
}

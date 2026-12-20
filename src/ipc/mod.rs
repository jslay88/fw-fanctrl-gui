//! Newline-delimited JSON protocol between the tray and window processes.

mod client;
mod protocol;

pub use client::{connect, Backend, SocketBackend};
pub use protocol::{
    ClientMessage, Display, Reply, Request, RequestResult, SavedDraft, ServerMessage, Welcome,
};

use std::io::{self, Write};
use std::path::PathBuf;

use serde::Serialize;

/// Path of the tray process's control socket.
///
/// Both candidate directories are private to the user, which is the access
/// control for this socket.
pub fn socket_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("fw-fanctrl-gui/control.sock")
}

/// Writes one message as a single JSON line.
pub fn send(writer: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    writer.write_all(&line)
}

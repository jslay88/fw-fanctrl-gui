//! Lifecycle of the window process.

use std::io;
use std::sync::Arc;

use super::Daemon;
use crate::ipc::{Display, ServerMessage};
use crate::log::log;

/// Blocks until a window process has exited.
pub(super) type WaitForExit = Box<dyn FnOnce() + Send>;

/// Starts window processes; replaced by a fake in tests.
pub(super) trait WindowLauncher: Send + Sync {
    /// Starts the window on `display`, by default the one of this process.
    fn launch(
        &self,
        activation_token: Option<&str>,
        display: Option<&Display>,
    ) -> io::Result<WaitForExit>;
}

#[derive(Default)]
pub(super) struct WindowProcess {
    running: bool,
    /// An open request made while the process was running, until the window
    /// reports that it is showing.
    unanswered: Option<OpenRequest>,
}

struct OpenRequest {
    activation_token: Option<String>,
}

impl Daemon {
    /// Shows the window: raises the running one or starts a new process.
    ///
    /// The running process may be on its way out and never react. In that case
    /// it is replaced as soon as it has exited.
    pub fn open_window(self: &Arc<Self>, activation_token: Option<String>) {
        let mut window = self.window.lock().unwrap();
        if window.running {
            window.unanswered = Some(OpenRequest {
                activation_token: activation_token.clone(),
            });
            self.hub
                .lock()
                .unwrap()
                .send(&ServerMessage::Activate { activation_token });
            return;
        }

        let display = self.display.lock().unwrap().clone();
        match self
            .launcher
            .launch(activation_token.as_deref(), display.as_ref())
        {
            Ok(wait_for_exit) => {
                window.running = true;
                let daemon = Arc::clone(self);
                std::thread::spawn(move || {
                    wait_for_exit();
                    daemon.window_exited();
                });
            }
            Err(error) => log(format_args!("failed to open the window: {error}")),
        }
    }

    /// Records that the window has attached or raised itself.
    pub(super) fn window_shown(&self) {
        self.window.lock().unwrap().unanswered = None;
    }

    fn window_exited(self: &Arc<Self>) {
        let exited = std::mem::take(&mut *self.window.lock().unwrap());
        if let Some(OpenRequest { activation_token }) = exited.unanswered {
            self.open_window(activation_token);
        }
    }
}

#[cfg(test)]
mod tests;

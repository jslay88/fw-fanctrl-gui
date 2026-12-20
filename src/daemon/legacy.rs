//! Handover from the Tauri releases (0.1.x), which may still be running when
//! the package is upgraded.

use std::fs;
use std::time::{Duration, Instant};

use rustix::process::{kill_process, Pid, Signal};
use zbus::blocking::{fdo::DBusProxy, Connection};

use crate::log::log;

/// Owned by a running 0.1.x, which does not know about the control socket.
const BUS_NAME: &str = "dev.jslay.fw-fanctrl-gui.SingleInstance";
const PROCESS_NAME: &str = "fw-fanctrl-gui";
const EXIT_TIMEOUT: Duration = Duration::from_secs(5);

/// Ends a running 0.1.x. Side by side, both would switch strategies, and the
/// old one would write its outdated settings over the current ones when quit.
/// SIGTERM ends it without saving.
pub(super) fn stop_previous_version() {
    // No bus or no owner means there is nothing to stop.
    let Some(pid) = owner().filter(|pid| is_app(*pid)) else {
        return;
    };
    log("stopping the previous version");
    if let Err(error) = kill_process(pid, Signal::TERM) {
        log(format_args!("stopping the previous version: {error}"));
        return;
    }
    let deadline = Instant::now() + EXIT_TIMEOUT;
    while is_app(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn owner() -> Option<Pid> {
    let bus = Connection::session().ok()?;
    let pid = DBusProxy::new(&bus)
        .ok()?
        .get_connection_unix_process_id(BUS_NAME.try_into().ok()?)
        .ok()?;
    Pid::from_raw(pid.try_into().ok()?)
}

/// Guards against signalling any other program.
fn is_app(pid: Pid) -> bool {
    fs::read_to_string(format!("/proc/{}/comm", pid.as_raw_nonzero()))
        .is_ok_and(|name| name.trim_end() == PROCESS_NAME)
}

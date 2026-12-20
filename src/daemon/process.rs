//! Process-level glue: single instance, production wiring, and exit.

use std::fs::{self, File};
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use super::window::{WaitForExit, WindowLauncher};
use super::{legacy, Daemon};
use crate::backup::BackupStore;
use crate::core::AppCore;
use crate::fanctrl::CliFanctrlClient;
use crate::hwmon::SysfsHwmonReader;
use crate::ipc::{self, ClientMessage, Display};
use crate::log::log;
use crate::power::SysfsPowerReader;
use crate::settings::SettingsStore;
use crate::systemd::SystemctlClient;
use crate::tray;

/// Argument that makes the binary run the window instead of the tray process.
pub const WINDOW_ARG: &str = "--window";

const ACTIVATION_TOKEN_VAR: &str = "XDG_ACTIVATION_TOKEN";

/// Runs the tray process, or hands over to the one already running.
pub fn run() -> io::Result<()> {
    let path = ipc::socket_path();
    let activation_token = std::env::var(ACTIVATION_TOKEN_VAR).ok();
    let Some(listener) = claim(&path, activation_token.clone())? else {
        return Ok(());
    };

    legacy::stop_previous_version();

    let (quit, quit_requested) = mpsc::channel();
    let daemon = Daemon::new(
        Arc::new(AppCore::new(
            Arc::new(CliFanctrlClient::new(resolve_fw_fanctrl_binary())),
            Arc::new(SystemctlClient),
            Arc::new(SysfsHwmonReader::default()),
            Arc::new(SysfsPowerReader::default()),
            BackupStore::default_location(),
        )),
        SettingsStore::default_location(),
        Box::new(ProcessLauncher),
        quit,
    );

    let accepting = Arc::clone(&daemon);
    std::thread::spawn(move || accepting.accept(&listener));
    if !daemon.settings().start_minimized {
        daemon.open_window(activation_token);
    }
    *daemon.tray.lock().unwrap() = tray::spawn(&daemon);

    // Off the main thread so that quitting works while a service call hangs.
    let polling = Arc::clone(&daemon);
    std::thread::spawn(move || polling.poll());

    let _ = quit_requested.recv();
    // Held until exit, so a launch racing with this one either reaches this
    // process or finds no socket, and never has its own socket removed.
    let _lock = lock(&path)?;
    remove_socket(&path)
}

/// Binds the control socket. When another tray process owns it, asks that one
/// to show its window and returns `None`.
fn claim(path: &Path, activation_token: Option<String>) -> io::Result<Option<UnixListener>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let _lock = lock(path)?;
    match UnixStream::connect(path) {
        Ok(mut stream) => {
            let open = ClientMessage::Open {
                activation_token,
                display: Display::from_vars(utf8_vars()),
            };
            ipc::send(&mut stream, &open)?;
            return Ok(None);
        }
        // Left behind by a process that did not exit cleanly, or absent.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            ) => {}
        Err(error) => return Err(error),
    }
    remove_socket(path)?;
    UnixListener::bind(path).map(Some)
}

/// The environment without variables that are not UTF-8, on which
/// `std::env::vars` panics.
fn utf8_vars() -> impl Iterator<Item = (String, String)> {
    std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
}

/// Serializes creating and removing the control socket across processes.
fn lock(socket: &Path) -> io::Result<File> {
    let file = File::create(socket.with_extension("lock"))?;
    file.lock()?;
    Ok(file)
}

fn remove_socket(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Resolves the fw-fanctrl CLI outside the `AppImage` `PATH` prefix.
/// `FW_FANCTRL_BIN` overrides it, for development against a fake service.
fn resolve_fw_fanctrl_binary() -> String {
    if let Ok(path) = std::env::var("FW_FANCTRL_BIN") {
        return path;
    }
    for candidate in ["/usr/bin/fw-fanctrl", "/usr/local/bin/fw-fanctrl"] {
        if Path::new(candidate).is_file() {
            return candidate.to_owned();
        }
    }
    "fw-fanctrl".to_owned()
}

impl Daemon {
    fn accept(self: &Arc<Self>, listener: &UnixListener) {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let daemon = Arc::clone(self);
                    std::thread::spawn(move || {
                        if let Err(error) = daemon.serve(&stream) {
                            log(format_args!("window connection: {error}"));
                        }
                    });
                }
                Err(error) => {
                    log(format_args!("accepting a connection: {error}"));
                    // Such as running out of file descriptors, which persists.
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        }
    }
}

/// Runs this binary again with [`WINDOW_ARG`].
struct ProcessLauncher;

impl WindowLauncher for ProcessLauncher {
    fn launch(
        &self,
        activation_token: Option<&str>,
        display: Option<&Display>,
    ) -> io::Result<WaitForExit> {
        // Through /proc so a package upgrade under a running tray process still
        // starts the matching version rather than a missing or newer file.
        let mut command = Command::new("/proc/self/exe");
        command.arg0(env!("CARGO_PKG_NAME")).arg(WINDOW_ARG);
        // Tokens are single use, so the one this process started with must not
        // be inherited.
        command.env_remove(ACTIVATION_TOKEN_VAR);
        if let Some(token) = activation_token {
            command.env(ACTIVATION_TOKEN_VAR, token);
        }
        for (name, value) in display.iter().flat_map(|display| display.vars()) {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        let mut child = command.spawn()?;
        Ok(Box::new(move || {
            let _ = child.wait();
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    #[test]
    fn the_first_launch_owns_the_socket_and_later_ones_ask_it_to_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app/control.sock");
        let listener = claim(&path, None).unwrap().expect("nobody owns it yet");

        assert!(claim(&path, Some("token".to_owned())).unwrap().is_none());

        let mut line = String::new();
        let (mut stream, _) = listener.accept().unwrap();
        stream.read_to_string(&mut line).unwrap();
        assert!(matches!(
            serde_json::from_str(&line).unwrap(),
            ClientMessage::Open { activation_token: Some(token), .. } if token == "token"
        ));
    }

    #[test]
    fn a_socket_left_by_a_dead_process_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("control.sock");
        drop(claim(&path, None).unwrap());
        assert!(path.exists());
        assert!(claim(&path, None).unwrap().is_some());
    }

    #[test]
    fn a_launch_waits_for_an_exiting_process_to_remove_its_socket() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("control.sock");
        let exiting = claim(&path, None).unwrap();
        let exit_lock = lock(&path).unwrap();

        let launch = std::thread::spawn({
            let path = path.clone();
            move || claim(&path, None).unwrap()
        });
        remove_socket(&path).unwrap();
        drop(exit_lock);

        assert!(launch.join().unwrap().is_some());
        assert!(path.exists());
        drop(exiting);
    }
}

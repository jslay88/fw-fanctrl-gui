//! Fixtures for tests of the tray process.

use std::io;
use std::os::unix::net::UnixListener;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use futures::channel::mpsc::UnboundedReceiver;
use futures::executor::block_on;
use futures::StreamExt;

use super::window::{WaitForExit, WindowLauncher};
use super::Daemon;
use crate::backup::BackupStore;
use crate::core::AppCore;
use crate::fanctrl::MockFanctrlClient;
use crate::hwmon::MockHwmonReader;
use crate::ipc::{self, Display, ServerMessage, SocketBackend, Welcome};
use crate::models::fixtures;
use crate::power::{MockPowerReader, PowerState};
use crate::settings::{AppSettings, SettingsStore};
use crate::systemd::MockSystemdClient;

/// How long tests wait for something that should happen right away.
pub const SOON: Duration = Duration::from_secs(5);
/// How long tests wait to see that nothing happens.
pub const NEVER: Duration = Duration::from_millis(50);

/// The boundaries of a daemon under test. The battery is charging and the
/// service reports [`fixtures::state`].
pub struct Setup {
    pub fanctrl: MockFanctrlClient,
    pub systemd: MockSystemdClient,
    pub settings: AppSettings,
}

impl Default for Setup {
    fn default() -> Self {
        let mut fanctrl = MockFanctrlClient::new();
        fanctrl.expect_state().returning(|| Ok(fixtures::state()));
        Self {
            fanctrl,
            systemd: MockSystemdClient::new(),
            settings: AppSettings::default(),
        }
    }
}

/// A daemon with the far ends of everything it talks to.
pub struct Running {
    pub daemon: Arc<Daemon>,
    pub launches: mpsc::Receiver<Launch>,
    pub quit: mpsc::Receiver<()>,
    pub dir: tempfile::TempDir,
}

/// A window process; dropping it makes the process exit.
pub struct Launch {
    pub activation_token: Option<String>,
    pub display: Option<Display>,
    _alive: mpsc::Sender<()>,
}

struct FakeLauncher(Mutex<mpsc::Sender<Launch>>);

impl WindowLauncher for FakeLauncher {
    fn launch(
        &self,
        activation_token: Option<&str>,
        display: Option<&Display>,
    ) -> io::Result<WaitForExit> {
        let (alive, exited) = mpsc::channel();
        let launch = Launch {
            activation_token: activation_token.map(str::to_owned),
            display: display.cloned(),
            _alive: alive,
        };
        self.0
            .lock()
            .unwrap()
            .send(launch)
            .map_err(io::Error::other)?;
        Ok(Box::new(move || {
            let _ = exited.recv();
        }))
    }
}

impl Setup {
    pub fn start(self) -> Running {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        store.save(&self.settings).unwrap();

        let mut hwmon = MockHwmonReader::new();
        hwmon.expect_fan_rpms().returning(|| vec![2000, 2200]);
        let mut power = MockPowerReader::new();
        power
            .expect_power_state()
            .returning(|| PowerState::Charging);
        power.expect_capacity().returning(|| Some(70));

        let (launcher, opened) = mpsc::channel();
        let (quit_sender, quit) = mpsc::channel();
        let daemon = Daemon::new(
            Arc::new(AppCore::new(
                Arc::new(self.fanctrl),
                Arc::new(self.systemd),
                Arc::new(hwmon),
                Arc::new(power),
                BackupStore::new(dir.path().join("backups")),
            )),
            store,
            Box::new(FakeLauncher(Mutex::new(launcher))),
            quit_sender,
        );
        Running {
            daemon,
            launches: opened,
            quit,
            dir,
        }
    }
}

/// Attaches a real client to the daemon and returns it with its welcome.
pub fn connect(running: &Running) -> (SocketBackend, UnboundedReceiver<ServerMessage>, Welcome) {
    let path = running.dir.path().join("control.sock");
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap();
    let (backend, mut messages) = ipc::connect(&path).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let daemon = Arc::clone(&running.daemon);
    std::thread::spawn(move || daemon.serve(&stream));

    let Some(ServerMessage::Welcome(welcome)) = block_on(messages.next()) else {
        panic!("expected a welcome first");
    };
    (backend, messages, *welcome)
}

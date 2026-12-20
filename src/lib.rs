//! Native GUI for fw-fanctrl, split into two processes that share one binary.
//!
//! The *tray process* ([`daemon`]) is long-lived and light: it polls telemetry,
//! owns settings and the charging override, and never initializes the GPU. The
//! *window process* ([`ui`]) is started on demand, talks to the tray process
//! over a Unix socket ([`ipc`]), and exits when the window closes so the
//! graphics driver memory goes with it.
//!
//! The app runs fully unprivileged: fan control goes through the fw-fanctrl
//! command socket (the root service writes its own config), and systemd unit
//! operations rely on systemctl's native polkit integration.

pub mod autostart;
pub mod backup;
pub mod config;
pub mod config_edit;
pub mod core;
pub mod curve;
pub mod daemon;
pub mod fanctrl;
pub mod history;
pub mod hwmon;
pub mod ipc;
mod log;
pub mod models;
pub mod porting;
pub mod power;
pub mod settings;
pub mod systemd;
pub mod tray;
pub mod ui;

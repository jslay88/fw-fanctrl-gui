//! `StatusNotifierItem` tray icon with the strategy menu.

use std::sync::Arc;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem};
use ksni::ToolTip;

use crate::daemon::Daemon;
use crate::ipc::Request;
use crate::log::log;
use crate::models::{ProbeStatus, TelemetrySnapshot};

const TITLE: &str = "Framework Fan Control";

/// Handle to the running tray icon.
pub struct TrayHandle {
    handle: Handle<TrayIcon>,
    shown: View,
}

impl TrayHandle {
    /// Updates the menu and tooltip when something they show has changed.
    pub fn sync(&mut self, snapshot: &TelemetrySnapshot) {
        let view = View::of(snapshot);
        if view != self.shown {
            self.shown = view.clone();
            self.handle.update(|tray| tray.view = view);
        }
    }
}

/// Starts the tray icon; `None` when the session bus is unavailable. A panel
/// that starts later, as happens at login, still picks the icon up.
pub fn spawn(daemon: &Arc<Daemon>) -> Option<TrayHandle> {
    let shown = View::Starting;
    let tray = TrayIcon {
        daemon: Arc::clone(daemon),
        view: shown.clone(),
        icon: decode_icon(include_bytes!("../assets/icons/tray/tray-icon-64.png")),
    };
    match tray.assume_sni_available(true).spawn() {
        Ok(handle) => Some(TrayHandle { handle, shown }),
        Err(error) => {
            log(format_args!("no tray icon: {error}"));
            None
        }
    }
}

/// Everything the menu and tooltip depend on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum View {
    Starting,
    Available {
        strategies: Vec<String>,
        current: String,
        is_default: bool,
        active: bool,
    },
    Unavailable(ProbeStatus),
}

impl View {
    fn of(snapshot: &TelemetrySnapshot) -> Self {
        match &snapshot.state {
            Some(state) => Self::Available {
                strategies: state
                    .configuration
                    .data
                    .strategies
                    .keys()
                    .cloned()
                    .collect(),
                current: state.strategy.clone(),
                is_default: state.is_default,
                active: state.active,
            },
            None => Self::Unavailable(snapshot.probe),
        }
    }

    fn tooltip(&self) -> String {
        match self {
            Self::Starting => TITLE.to_owned(),
            Self::Available { active: false, .. } => format!("{TITLE}: paused"),
            Self::Available { current, .. } => format!("{TITLE}: {current}"),
            Self::Unavailable(ProbeStatus::NotInstalled) => "fw-fanctrl is not installed".into(),
            Self::Unavailable(ProbeStatus::Unsupported) => "fw-fanctrl version unsupported".into(),
            Self::Unavailable(_) => "fw-fanctrl service unavailable".into(),
        }
    }
}

struct TrayIcon {
    daemon: Arc<Daemon>,
    view: View,
    icon: ksni::Icon,
}

impl TrayIcon {
    fn request(&self, request: Request) {
        self.daemon.submit(request, |result| {
            if let Err(error) = result {
                log(error);
            }
        });
    }

    fn open(&self) {
        let token = ksni::current_xdg_activation_token();
        let daemon = Arc::clone(&self.daemon);
        std::thread::spawn(move || daemon.open_window(token));
    }
}

impl ksni::Tray for TrayIcon {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        env!("CARGO_PKG_NAME").to_owned()
    }

    fn title(&self) -> String {
        TITLE.to_owned()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.view.tooltip(),
            ..ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut menu = vec![
            item("Open Framework Fan Control", true, Self::open),
            MenuItem::Separator,
        ];
        match &self.view {
            View::Starting => {}
            View::Available {
                strategies,
                current,
                is_default,
                active,
            } => {
                menu.push(strategy_items(strategies, active.then_some(current)));
                menu.push(MenuItem::Separator);
                menu.push(item("Reset to default", !is_default, |tray| {
                    tray.request(Request::ResetStrategy);
                }));
                menu.push(if *active {
                    item("Pause fan control", true, |tray| {
                        tray.request(Request::Pause);
                    })
                } else {
                    item("Resume fan control", true, |tray| {
                        tray.request(Request::Resume);
                    })
                });
                menu.push(MenuItem::Separator);
            }
            View::Unavailable(_) => {
                menu.push(item(&self.view.tooltip(), false, |_| {}));
                menu.push(MenuItem::Separator);
            }
        }
        menu.push(item("Quit", true, |tray| tray.daemon.quit()));
        menu
    }
}

fn item(
    label: &str,
    enabled: bool,
    activate: impl Fn(&TrayIcon) + Send + 'static,
) -> MenuItem<TrayIcon> {
    StandardItem {
        label: label.to_owned(),
        enabled,
        activate: Box::new(move |tray| activate(tray)),
        ..StandardItem::default()
    }
    .into()
}

fn strategy_items(strategies: &[String], selected: Option<&String>) -> MenuItem<TrayIcon> {
    let names = strategies.to_vec();
    RadioGroup {
        // An index past the end selects nothing.
        selected: strategies
            .iter()
            .position(|name| Some(name) == selected)
            .unwrap_or(usize::MAX),
        select: Box::new(move |tray: &mut TrayIcon, index| {
            tray.request(Request::SetStrategy(names[index].clone()));
        }),
        options: strategies
            .iter()
            .map(|name| RadioItem {
                // A single underscore would mark an access key.
                label: name.replace('_', "__"),
                ..RadioItem::default()
            })
            .collect(),
    }
    .into()
}

/// Converts an 8-bit grayscale PNG with alpha to ARGB32 in network byte order.
fn decode_icon(png: &[u8]) -> ksni::Icon {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .expect("the embedded icon is a valid PNG");
    let info = reader.info();
    assert_eq!(
        (info.color_type, info.bit_depth),
        (png::ColorType::GrayscaleAlpha, png::BitDepth::Eight),
        "the embedded icon has another pixel format"
    );
    let width = i32::try_from(info.width).expect("the embedded icon is small");
    let height = i32::try_from(info.height).expect("the embedded icon is small");
    let size = reader
        .output_buffer_size()
        .expect("the embedded icon is small");
    let mut pixels = vec![0; size];
    reader
        .next_frame(&mut pixels)
        .expect("the embedded icon is a valid PNG");
    ksni::Icon {
        width,
        height,
        data: pixels
            .as_chunks()
            .0
            .iter()
            .flat_map(|&[gray, alpha]| [alpha, gray, gray, gray])
            .collect(),
    }
}

#[cfg(test)]
mod tests;

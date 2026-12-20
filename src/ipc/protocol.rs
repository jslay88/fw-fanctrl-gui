//! Message types; see [`crate::daemon`] for the semantics of each request.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::core::Role;
use crate::history::TelemetryHistory;
use crate::models::{FanctrlConfig, ServiceStatus, TelemetrySnapshot};
use crate::settings::AppSettings;
use crate::systemd::UnitAction;

/// An operation the window asks the tray process to perform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Request {
    SetStrategy(String),
    ResetStrategy,
    Pause,
    Resume,
    ApplyConfig(FanctrlConfig),
    AssignRole(Role, String),
    ServiceStatus,
    ServiceAction(UnitAction),
    UpdateSettings(AppSettings),
}

/// Successful outcome of a [`Request`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reply {
    Done,
    ServiceStatus(ServiceStatus),
}

/// Outcome of a request; errors are user-facing messages.
pub type RequestResult = Result<Reply, String>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClientMessage {
    /// Sent by a second launch: show the window, then disconnect.
    Open {
        activation_token: Option<String>,
        display: Display,
    },
    /// Sent by the window: subscribe to [`ServerMessage`]s.
    Attach,
    /// Sent by the window after raising itself for [`ServerMessage::Activate`].
    Activated,
    /// Sent by the window whenever its unsaved edits change, so that they
    /// survive closing it. `None` when there are none.
    KeepDraft(Option<Box<SavedDraft>>),
    Request {
        id: u64,
        request: Request,
    },
}

/// Environment variables that lead a process to the user's display.
///
/// The tray process can outlive a login session, and its own variables then
/// point to a display that no longer exists.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Display(BTreeMap<String, String>);

impl Display {
    const VARIABLES: [&str; 5] = [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "XAUTHORITY",
        "XDG_SESSION_TYPE",
        "XDG_CURRENT_DESKTOP",
    ];

    /// Picks the relevant variables out of an environment.
    pub fn from_vars(vars: impl Iterator<Item = (String, String)>) -> Self {
        Self(
            vars.filter(|(name, _)| Self::VARIABLES.contains(&name.as_str()))
                .collect(),
        )
    }

    /// Every variable with its value, or `None` if it must not be set.
    pub fn vars(&self) -> impl Iterator<Item = (&'static str, Option<&str>)> {
        Self::VARIABLES
            .into_iter()
            .map(|name| (name, self.0.get(name).map(String::as_str)))
    }
}

/// Unsaved edits of the curve editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedDraft {
    pub config: FanctrlConfig,
    pub selected: String,
    /// The service configuration the edits are based on.
    pub baseline: FanctrlConfig,
    /// New names of strategies by their name in `baseline`.
    pub renames: BTreeMap<String, String>,
}

/// Everything a newly attached window needs to render.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub settings: AppSettings,
    pub history: TelemetryHistory,
    pub snapshot: Option<TelemetrySnapshot>,
    /// Left by the previous window.
    pub draft: Option<Box<SavedDraft>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServerMessage {
    Welcome(Box<Welcome>),
    Telemetry(Box<TelemetrySnapshot>),
    Reply {
        id: u64,
        result: RequestResult,
    },
    /// Raise the window. Answer with [`ClientMessage::Activated`]: a window that
    /// exits without answering is replaced by a new one.
    Activate {
        activation_token: Option<String>,
    },
    /// The tray process is gone; close the window. Never sent: the client raises
    /// it when the connection ends.
    Quit,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::fixtures;

    #[test]
    fn messages_round_trip_on_a_single_line() {
        let request = ClientMessage::Request {
            id: 7,
            request: Request::ApplyConfig(fixtures::config()),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(!json.contains('\n'));
        assert_eq!(
            serde_json::from_str::<ClientMessage>(&json).unwrap(),
            request
        );

        let reply = ServerMessage::Reply {
            id: 7,
            result: Err("line one\nline two".to_owned()),
        };
        let json = serde_json::to_string(&reply).unwrap();
        assert!(!json.contains('\n'));
        assert_eq!(serde_json::from_str::<ServerMessage>(&json).unwrap(), reply);
    }

    #[test]
    fn a_display_names_the_variables_that_must_not_be_set() {
        let vars = [("DISPLAY", ":1"), ("HOME", "/root")];
        let display = Display::from_vars(vars.map(|(k, v)| (k.into(), v.into())).into_iter());
        let vars: Vec<_> = display.vars().collect();
        assert!(vars.contains(&("DISPLAY", Some(":1"))));
        assert!(vars.contains(&("WAYLAND_DISPLAY", None)));
        assert!(!vars.iter().any(|(name, _)| *name == "HOME"));
    }

    #[test]
    fn config_order_survives_the_wire() {
        let json = serde_json::to_string(&Request::ApplyConfig(fixtures::config())).unwrap();
        let Request::ApplyConfig(config) = serde_json::from_str(&json).unwrap() else {
            panic!("wrong variant");
        };
        let names: Vec<_> = config.strategies.keys().map(String::as_str).collect();
        assert_eq!(names, ["quiet", "balanced", "agile"]);
    }
}

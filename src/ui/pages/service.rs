use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::Disableable;
use gpui_kit::{
    div, prelude::*, Context, Entity, Hsla, IntoElement, Render, Role, SharedString, Task,
    TestSupportExt, Window,
};

use crate::ipc::{Reply, Request};
use crate::models::{ProbeStatus, ServiceStatus};
use crate::systemd::UnitAction;
use crate::ui::model::AppModel;
use crate::ui::theme::Palette;
use crate::ui::widgets::{banner, button, card, hint, link, Tone};

const UPSTREAM_URL: &str = "https://github.com/TamtamHero/fw-fanctrl";

/// systemd unit control. The desktop shows an authentication dialog for
/// actions that need privileges.
pub struct ServicePage {
    model: Entity<AppModel>,
    status: Option<ServiceStatus>,
    error: Option<SharedString>,
    pending: Option<UnitAction>,
    /// The latest status query; replacing it discards an older answer.
    query: Task<()>,
}

impl ServicePage {
    pub fn new(model: Entity<AppModel>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            status: None,
            error: None,
            pending: None,
            query: Task::ready(()),
        }
    }

    /// Brings the page up to date when it is opened.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.query_status(cx);
        cx.notify();
    }

    fn query_status(&mut self, cx: &mut Context<Self>) {
        let reply = self.model.read(cx).request(Request::ServiceStatus);
        self.query = cx.spawn(async move |this, cx| {
            let result = reply.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Reply::ServiceStatus(status)) => this.status = Some(status),
                    Ok(Reply::Done) => {}
                    Err(error) => this.error = Some(error.into()),
                }
                cx.notify();
            });
        });
    }

    fn run(&mut self, action: UnitAction, cx: &mut Context<Self>) {
        self.pending = Some(action);
        self.error = None;
        cx.notify();
        let reply = self.model.read(cx).request(Request::ServiceAction(action));
        cx.spawn(async move |this, cx| {
            let result = reply.await;
            let _ = this.update(cx, |this, cx| {
                this.pending = None;
                this.error = result.err().map(Into::into);
                this.query_status(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn banners(&self, cx: &mut Context<Self>) -> impl Iterator<Item = impl IntoElement> {
        let probe = self.model.read(cx).snapshot().map(|s| s.probe);
        let not_installed = (probe == Some(ProbeStatus::NotInstalled)).then(|| {
            banner("not-installed", Tone::Error, cx)
                .flex()
                .flex_wrap()
                .gap_x_1()
                .child("fw-fanctrl is not installed. Install it from")
                .child(link("upstream", UPSTREAM_URL, UPSTREAM_URL).test_support())
                .child("and restart this app.")
        });
        let unsupported = (probe == Some(ProbeStatus::Unsupported)).then(|| {
            banner("unsupported", Tone::Error, cx).child(
                "The installed fw-fanctrl version does not support the JSON API required by this \
                 app. Please upgrade to a recent release.",
            )
        });
        let error = self.error.clone().map(|error| {
            banner("service-error", Tone::Error, cx)
                .aria_label(error.clone())
                .child(error)
        });
        let stopped = self
            .status
            .as_ref()
            .is_some_and(|s| !is_active(s))
            .then(|| {
                banner("service-stopped", Tone::Warning, cx).child(
                "The fw-fanctrl service is not running. Fan monitoring and control will not work \
                 until the service is started.",
            )
            });
        [not_installed, unsupported, error, stopped]
            .into_iter()
            .flatten()
            .map(TestSupportExt::test_support)
    }

    fn status_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let content = div().flex().flex_col().gap_1().text_sm();
        let content = match &self.status {
            None => content
                .text_color(palette.muted)
                .child("Reading service status..."),
            Some(status) => {
                let active_color = if is_active(status) {
                    palette.success
                } else {
                    palette.danger_hover
                };
                let enabled_color = if is_enabled(status) {
                    palette.success
                } else {
                    palette.muted
                };
                content
                    .child(state_line(
                        "state",
                        "State:",
                        &status.active_state,
                        active_color,
                    ))
                    .child(state_line(
                        "startup",
                        "Startup:",
                        &status.enabled_state,
                        enabled_color,
                    ))
            }
        };
        card(Some("Service status"), cx).child(content)
    }

    fn control_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (toggle, toggle_label) = if self.status.as_ref().is_some_and(is_active) {
            (UnitAction::Stop, "Stop service")
        } else {
            (UnitAction::Start, "Start service")
        };
        let (boot, boot_label) = if self.status.as_ref().is_some_and(is_enabled) {
            (UnitAction::Disable, "Disable at boot")
        } else {
            (UnitAction::Enable, "Enable at boot")
        };
        let busy = self.pending.is_some();
        let actions = [
            (toggle, toggle_label),
            (UnitAction::Restart, "Restart service"),
            (boot, boot_label),
        ]
        .map(|(action, label)| {
            let label = if self.pending == Some(action) {
                "Waiting for authorization..."
            } else {
                label
            };
            button(action.as_str(), label)
                .when(action == UnitAction::Stop, ButtonVariants::danger)
                .disabled(busy)
                .on_click(cx.listener(move |this, _, _, cx| this.run(action, cx)))
        });
        card(Some("Service control"), cx)
            .child(
                hint(
                    "These operations require administrator privileges; your desktop will show an \
                     authentication dialog.",
                    cx,
                )
                .mb_3(),
            )
            .child(
                div().flex().flex_wrap().gap_2().children(actions).child(
                    button("refresh-status", "Refresh status")
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.query_status(cx))),
                ),
            )
    }
}

fn is_active(status: &ServiceStatus) -> bool {
    status.active_state == "active"
}

fn is_enabled(status: &ServiceStatus) -> bool {
    status.enabled_state == "enabled"
}

fn state_line(id: &'static str, label: &'static str, state: &str, color: Hsla) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(format!("{label} {state}"))
        .test_support()
        .flex()
        .gap_1()
        .child(label)
        .child(div().text_color(color).child(state.to_owned()))
}

impl Render for ServicePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.banners(cx))
            .child(self.status_card(cx))
            .child(self.control_card(cx))
    }
}

#[cfg(test)]
mod tests;

mod controls;

use std::io;

use futures::future::BoxFuture;
use gpui_kit::{
    div, prelude::*, px, Context, Div, Entity, Focusable, IntoElement, Render, SharedString,
    TestSupportExt, Window,
};

use crate::autostart;
use crate::core::Role;
use crate::ipc::{Request, RequestResult};
use crate::settings::AppSettings;
use crate::ui::controls::{NumberChanged, Picked};
use crate::ui::model::AppModel;
use crate::ui::widgets::{banner, card, checkbox, hint, Tone};
use controls::{Controls, THEMES};

/// Launching at login, mockable for tests.
#[cfg_attr(test, mockall::automock)]
trait Autostart {
    fn is_enabled(&self) -> bool;
    fn set_enabled(&self, enabled: bool) -> io::Result<()>;
}

struct UserAutostart;

impl Autostart for UserAutostart {
    fn is_enabled(&self) -> bool {
        autostart::is_enabled()
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        autostart::set_enabled(enabled)
    }
}

/// App preferences: theme, autostart, strategy roles, and poll interval.
pub struct SettingsPage {
    model: Entity<AppModel>,
    autostart: Box<dyn Autostart>,
    launch_at_login: bool,
    error: Option<SharedString>,
    controls: Controls,
}

impl SettingsPage {
    pub fn new(model: Entity<AppModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_autostart(model, Box::new(UserAutostart), window, cx)
    }

    fn with_autostart(
        model: Entity<AppModel>,
        autostart: Box<dyn Autostart>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let controls = Controls::new(&model.read(cx).settings().clone(), window, cx);
        cx.observe_in(&model, window, |this, _, window, cx| this.sync(window, cx))
            .detach();
        let Controls {
            theme,
            default_strategy,
            battery_strategy,
            charging_strategy,
            charged_percent,
            poll_interval,
        } = &controls;
        cx.subscribe_in(theme, window, |this, _, Picked(label), window, cx| {
            let picked = THEMES.into_iter().find(|(_, name)| *name == label.as_ref());
            if let Some((theme, _)) = picked {
                this.update_settings(|s| s.theme = theme, window, cx);
            }
        })
        .detach();
        cx.subscribe_in(default_strategy, window, |this, _, picked, window, cx| {
            this.assign_role(Role::Default, picked, window, cx);
        })
        .detach();
        cx.subscribe_in(battery_strategy, window, |this, _, picked, window, cx| {
            this.assign_role(Role::Battery, picked, window, cx);
        })
        .detach();
        cx.subscribe_in(charging_strategy, window, |this, _, picked, window, cx| {
            let Picked(name) = picked;
            this.update_settings(|s| s.charging_strategy = name.to_string(), window, cx);
        })
        .detach();
        cx.subscribe_in(charged_percent, window, |this, _, changed, window, cx| {
            if let NumberChanged(Some(percent)) = *changed {
                let percent = u8::try_from(percent).unwrap_or(u8::MAX);
                this.update_settings(|s| s.charged_threshold_percent = percent, window, cx);
            }
        })
        .detach();
        cx.subscribe_in(poll_interval, window, |this, _, changed, window, cx| {
            if let NumberChanged(Some(interval)) = *changed {
                this.update_settings(|s| s.poll_interval_ms = interval.into(), window, cx);
            }
        })
        .detach();

        let mut page = Self {
            launch_at_login: false,
            model,
            autostart,
            error: None,
            controls,
        };
        page.refresh(cx);
        page.sync(window, cx);
        page
    }

    /// Brings the page up to date when it is opened.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.launch_at_login = self.autostart.is_enabled();
        cx.notify();
    }

    /// Shows the current settings and service configuration in the controls.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let settings = model.settings().clone();
        let config = model.config().cloned();
        self.controls.sync(&settings, config.as_ref(), window, cx);
        cx.notify();
    }

    fn update_settings(
        &mut self,
        edit: impl FnOnce(&mut AppSettings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = self
            .model
            .update(cx, |model, cx| model.update_settings(edit, cx));
        self.report(outcome, window, cx);
    }

    /// Gives a role to the picked strategy. The tray process edits the service
    /// configuration, because the one shown here can be out of date.
    fn assign_role(
        &mut self,
        role: Role,
        Picked(name): &Picked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let request = Request::AssignRole(role, name.to_string());
        let outcome = self.model.read(cx).request(request);
        self.report(outcome, window, cx);
    }

    /// Replaces the shown error with the one from `outcome`, if any.
    fn report(
        &mut self,
        outcome: BoxFuture<'static, RequestResult>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            if let Err(error) = outcome.await {
                let _ = this.update_in(cx, |this, window, cx| this.fail(error, window, cx));
            }
        })
        .detach();
    }

    /// Shows `error` and puts the controls back to what is in effect.
    fn fail(&mut self, error: String, window: &mut Window, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        self.sync(window, cx);
    }

    fn set_launch_at_login(&mut self, enabled: bool, cx: &mut Context<Self>) {
        match self.autostart.set_enabled(enabled) {
            Ok(()) => {
                self.launch_at_login = enabled;
                self.error = None;
            }
            Err(error) => self.error = Some(format!("failed to change autostart: {error}").into()),
        }
        cx.notify();
    }

    fn startup_card(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let start_minimized = self.model.read(cx).settings().start_minimized;
        let launch = cx.listener(|this, checked: &bool, _, cx| {
            this.set_launch_at_login(*checked, cx);
        });
        let minimize = cx.listener(|this, &checked: &bool, window, cx| {
            this.update_settings(|s| s.start_minimized = checked, window, cx);
        });
        let content = stack()
            .items_start()
            .child(checkbox(
                "launch-at-login",
                "Launch at login",
                self.launch_at_login,
                false,
                launch,
                window,
                cx,
            ))
            .child(checkbox(
                "start-minimized",
                "Start minimized to tray",
                start_minimized,
                false,
                minimize,
                window,
                cx,
            ));
        card(Some("Startup"), cx).child(content)
    }

    fn roles_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let content = stack()
            .child(row("Default strategy").child(self.controls.default_strategy.clone()))
            .child(row("Strategy on battery").child(self.controls.battery_strategy.clone()))
            .child(row("Strategy while charging").child(self.controls.charging_strategy.clone()))
            .child(hint(
                "Default and on-battery are stored in the fw-fanctrl configuration and apply \
                 immediately. The charging strategy is handled by this app: it applies while the \
                 battery is charging and the default returns when charging finishes. All three \
                 can also be assigned from the Fan Curves tab.",
                cx,
            ));
        card(Some("Strategy roles"), cx).child(content)
    }

    fn battery_card(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.model.read(cx).settings().charged_threshold_enabled;
        let toggle = cx.listener(|this, &checked: &bool, window, cx| {
            this.update_settings(|s| s.charged_threshold_enabled = checked, window, cx);
        });
        let content = stack()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_sm()
                    .child(checkbox(
                        "charged-threshold",
                        "Treat battery as charged at",
                        enabled,
                        false,
                        toggle,
                        window,
                        cx,
                    ))
                    .child(
                        div()
                            .w(px(80.))
                            .child(self.controls.charged_percent.clone()),
                    )
                    .child("%"),
            )
            .child(hint(
                "With a battery charge limit the system may report “charging” indefinitely \
                 without ever reaching full. Enable this so the charging strategy releases once \
                 the battery reaches the given percentage.",
                cx,
            ));
        card(Some("Battery"), cx).child(content)
    }

    fn telemetry_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let field = self.controls.poll_interval.clone();
        card(Some("Telemetry"), cx).child(
            row("Poll interval (ms)")
                .id("poll-interval-row")
                .test_support()
                .child(div().w(px(112.)).child(field.clone()))
                .on_click(move |_, window, cx| field.focus_handle(cx).focus(window, cx)),
        )
    }
}

fn stack() -> Div {
    div().flex().flex_col().gap_2()
}

/// A fixed-width label; add the control with `.child(..)`.
fn row(label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .text_sm()
        .child(div().w(px(160.)).flex_none().child(label))
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(576.))
            .flex()
            .flex_col()
            .gap_3()
            .children(self.error.clone().map(|error| {
                banner("settings-error", Tone::Error, cx)
                    .aria_label(error.clone())
                    .test_support()
                    .child(error)
            }))
            .child(
                card(Some("Appearance"), cx).child(row("Theme").child(self.controls.theme.clone())),
            )
            .child(self.startup_card(window, cx))
            .child(self.roles_card(cx))
            .child(self.battery_card(window, cx))
            .child(self.telemetry_card(cx))
    }
}

#[cfg(test)]
mod tests;

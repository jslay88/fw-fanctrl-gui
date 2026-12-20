//! Live status: temperatures, fan speed, and quick strategy controls.

use std::collections::VecDeque;

use gpui_kit::component::Disableable;
use gpui_kit::{
    div, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement, Pixels, Render,
    Role, SharedString, Subscription, TestSupportExt, Window,
};

use crate::ipc::Request;
use crate::models::FanctrlState;
use crate::power::PowerState;
use crate::ui::controls::{Picked, Picker};
use crate::ui::model::AppModel;
use crate::ui::sparkline::sparkline;
use crate::ui::theme::Palette;
use crate::ui::widgets::{banner, button, card, hint, Tone};

/// Windows at least this wide show all metrics in one row.
const WIDE: Pixels = px(1024.);
/// Inside radius of a card's border.
const CARD_RADIUS: Pixels = px(11.);

pub struct DashboardPage {
    model: Entity<AppModel>,
    strategy: Entity<Picker>,
    /// A request is running; the controls are disabled meanwhile.
    busy: bool,
    error: Option<SharedString>,
    _subscriptions: [Subscription; 2],
}

impl DashboardPage {
    pub fn new(model: Entity<AppModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let strategy = cx.new(|cx| Picker::new("strategy", "Strategy", window, cx));
        let subscriptions = [
            cx.observe_in(&model, window, |this, _, window, cx| {
                // A choice stays on display until its request is answered.
                if !this.busy {
                    this.sync_strategy(window, cx);
                }
                cx.notify();
            }),
            cx.subscribe_in(&strategy, window, |this, _, Picked(name), window, cx| {
                this.run(Request::SetStrategy(name.to_string()), window, cx);
            }),
        ];
        let mut page = Self {
            model,
            strategy,
            busy: false,
            error: None,
            _subscriptions: subscriptions,
        };
        page.sync_strategy(window, cx);
        page
    }

    /// Brings the page up to date when it is opened.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
    }

    /// Makes the picker show the service's strategies and the active one.
    fn sync_strategy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.model.read(cx).state() else {
            return;
        };
        let active = state.strategy.clone();
        let options = state
            .configuration
            .data
            .strategies
            .keys()
            .map(|name| (name.clone().into(), name.clone().into()))
            .collect();
        self.strategy.update(cx, |picker, cx| {
            picker.set_options(options, &active, window, cx);
        });
    }

    fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        self.strategy
            .update(cx, |picker, cx| picker.set_disabled(busy, cx));
        cx.notify();
    }

    fn run(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        let picked = matches!(request, Request::SetStrategy(_));
        self.error = None;
        self.set_busy(true, cx);
        let outcome = self.model.read(cx).request(request);
        cx.spawn_in(window, async move |this, cx| {
            let outcome = outcome.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.set_busy(false, cx);
                // The telemetry confirming a successful choice is still on its
                // way, so syncing now would briefly show the old strategy.
                if !picked || outcome.is_err() {
                    this.sync_strategy(window, cx);
                }
                this.error = outcome.err().map(Into::into);
            });
        })
        .detach();
    }

    fn metrics(
        &self,
        state: &FanctrlState,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let model = self.model.read(cx);
        let history = model.history();
        let rpms = model.snapshot().map_or(&[][..], |it| &it.fan_rpms);
        let wide = window.viewport_size().width >= WIDE;
        div()
            .grid()
            .grid_cols(if wide { 4 } else { 2 })
            .gap_3()
            .child(metric(
                "Temperature",
                format!("{:.1}°C", state.temperature),
                format!("avg {:.1}°C", state.moving_average_temperature),
                (&history.temperature, Some(100.)),
                cx,
            ))
            .child(metric(
                "Effective temp",
                format!("{:.1}°C", state.effective_temperature),
                "used for the curve",
                (&history.effective_temperature, Some(100.)),
                cx,
            ))
            .child(metric(
                "Fan speed",
                format!("{}%", state.speed.round()),
                "target",
                (&history.speed, Some(100.)),
                cx,
            ))
            .child(metric(
                "Fan RPM",
                rpm_value(rpms),
                rpm_detail(rpms),
                (&history.rpm, None),
                cx,
            ))
    }

    fn controls(&self, state: &FanctrlState, cx: &mut Context<Self>) -> impl IntoElement {
        let power = self
            .model
            .read(cx)
            .snapshot()
            .and_then(|snapshot| power_label(snapshot.power));
        let (toggle, label) = if state.active {
            (Request::Pause, "Pause fan control")
        } else {
            (Request::Resume, "Resume fan control")
        };
        let row = || div().flex().flex_wrap().items_center().gap_2();
        let strategy = row()
            .child(self.strategy.clone())
            .child(if state.is_default {
                status("default-strategy", "default strategy", cx)
            } else {
                button("reset-strategy", "Reset to default")
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run(Request::ResetStrategy, window, cx);
                    }))
                    .into_any_element()
            });
        let toggle = button("toggle-control", label)
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.run(toggle.clone(), window, cx);
            }));
        card(Some("Active strategy"), cx).child(
            div().flex().flex_col().gap_3().child(strategy).child(
                row()
                    .child(toggle)
                    .children(power.map(|label| status("power", label, cx))),
            ),
        )
    }
}

impl Render for DashboardPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let Some(state) = model.state().cloned() else {
            let message: SharedString = model
                .snapshot()
                .and_then(|snapshot| snapshot.error.clone())
                .map_or("Waiting for the fw-fanctrl service...".into(), Into::into);
            return card(None, cx)
                .id("waiting")
                .role(Role::Status)
                .aria_label(message.clone())
                .test_support()
                .text_sm()
                .text_color(Palette::of(cx).muted)
                .child(message)
                .into_any_element();
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.error.clone().map(|error| {
                banner("dashboard-error", Tone::Error, cx)
                    .aria_label(error.clone())
                    .test_support()
                    .child(error)
            }))
            .when(!state.active, |page| {
                let text = "Fan control is paused; the EC is using its default behavior.";
                page.child(
                    banner("paused", Tone::Warning, cx)
                        .aria_label(text)
                        .test_support()
                        .child(text),
                )
            })
            .child(self.metrics(&state, window, cx))
            .child(self.controls(&state, cx))
            .into_any_element()
    }
}

/// Card with a reading in front of its `(values, scale maximum)` history.
fn metric(
    label: &'static str,
    value: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    (values, max): (&VecDeque<f64>, Option<f64>),
    cx: &Context<DashboardPage>,
) -> impl IntoElement {
    let (value, detail) = (value.into(), detail.into());
    card(None, cx)
        .id(label)
        .role(Role::Group)
        .aria_label(label)
        .aria_value(value.clone())
        .aria_description(detail.clone())
        .test_support()
        .relative()
        .overflow_hidden()
        .children(sparkline(
            format!("sparkline-{label}"),
            values,
            max,
            CARD_RADIUS,
            cx,
        ))
        .child(
            div()
                .relative()
                .line_height(px(16.))
                .child(hint(label.to_uppercase(), cx).font_weight(FontWeight::MEDIUM))
                .child(
                    div()
                        .mt(px(1.))
                        .text_2xl()
                        .line_height(px(32.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .child(hint(detail, cx)),
        )
}

/// Small text next to a control.
fn status(id: &'static str, text: &'static str, cx: &Context<DashboardPage>) -> AnyElement {
    hint(text, cx)
        .id(id)
        .role(Role::Status)
        .aria_label(text)
        .test_support()
        .into_any_element()
}

fn rpm_value(rpms: &[u32]) -> String {
    if rpms.is_empty() {
        return "n/a".to_owned();
    }
    let rpms: Vec<_> = rpms.iter().map(u32::to_string).collect();
    rpms.join(" / ")
}

fn rpm_detail(rpms: &[u32]) -> String {
    if rpms.len() > 1 {
        format!("{} fans", rpms.len())
    } else {
        "measured".to_owned()
    }
}

fn power_label(power: PowerState) -> Option<&'static str> {
    match power {
        PowerState::Charging => Some("Charging"),
        PowerState::Discharging => Some("On battery"),
        PowerState::AcIdle => Some("On AC"),
        PowerState::Unknown => None,
    }
}

#[cfg(test)]
mod tests;

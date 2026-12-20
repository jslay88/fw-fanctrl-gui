//! Fan curve editor: the strategy list, the chart, and an explicit apply step.

mod draft;
mod files;
mod view;

use gpui_kit::{AppContext, Context, Entity, SharedString, Subscription, Window};

use crate::ipc::Request;
use crate::porting::{export_config, export_strategy, parse_import};
use crate::ui::controls::{NumberChanged, NumberField};
use crate::ui::curve_chart::{CurveChart, CurveEdited};
use crate::ui::model::AppModel;
use crate::ui::sidebar::{Sidebar, SidebarEvent, Strategies};
use draft::Draft;

/// Allowed values, in seconds, for the settings of a strategy.
const SECONDS: std::ops::RangeInclusive<u32> = 1..=600;

/// Edits a draft of the configuration. The draft follows the service until the
/// user changes something and reaches the service only when applied.
pub struct CurvesPage {
    model: Entity<AppModel>,
    /// `None` until the service has reported a configuration.
    draft: Option<Draft>,
    error: Option<SharedString>,
    sidebar: Entity<Sidebar>,
    chart: Entity<CurveChart>,
    update_frequency: Entity<NumberField>,
    moving_average: Entity<NumberField>,
    _subscriptions: Vec<Subscription>,
}

impl CurvesPage {
    pub fn new(model: Entity<AppModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sidebar = cx.new(Sidebar::new);
        let chart = cx.new(|cx| CurveChart::new(Vec::new(), window, cx));
        let mut field = |id, label| {
            cx.new(|cx| NumberField::new(id, label, SECONDS, 1, None, window, cx).optional())
        };
        let update_frequency = field("update-frequency", "Update frequency (s)");
        let moving_average = field("moving-average", "Moving average window (s)");
        let subscriptions = vec![
            cx.observe_in(&model, window, |this, _, window, cx| this.sync(window, cx)),
            cx.subscribe_in(&sidebar, window, Self::on_sidebar_event),
            cx.subscribe_in(
                &chart,
                window,
                |this, _, event: &CurveEdited, window, cx| {
                    this.change(window, cx, |draft| draft.set_curve(event.0.clone()));
                },
            ),
            cx.subscribe_in(
                &update_frequency,
                window,
                |this, _, event: &NumberChanged, window, cx| {
                    this.change(window, cx, |draft| draft.set_update_frequency(event.0));
                },
            ),
            cx.subscribe_in(
                &moving_average,
                window,
                |this, _, event: &NumberChanged, window, cx| {
                    this.change(window, cx, |draft| draft.set_moving_average(event.0));
                },
            ),
        ];
        let mut page = Self {
            model,
            draft: None,
            error: None,
            sidebar,
            chart,
            update_frequency,
            moving_average,
            _subscriptions: subscriptions,
        };
        page.sync(window, cx);
        page
    }

    /// Takes in the latest telemetry and settings.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        if let Some(config) = model.config() {
            match &mut self.draft {
                Some(draft) => draft.sync(config),
                None => {
                    self.draft = Some(match model.draft() {
                        Some(saved) => Draft::resume(saved.clone(), config),
                        None => Draft::new(config.clone()),
                    });
                }
            }
        }
        self.follow_rename(cx);
        self.refresh(window, cx);
    }

    /// Keeps the charging strategy assigned after its rename was applied.
    fn follow_rename(&mut self, cx: &mut Context<Self>) {
        let charging = &self.model.read(cx).settings().charging_strategy;
        let renamed = self
            .draft
            .as_mut()
            .and_then(|draft| draft.take_applied_rename(charging));
        if let Some(name) = renamed {
            self.set_charging(name, cx);
        }
    }

    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Draft),
    ) {
        self.try_change(window, cx, |draft| {
            change(draft);
            Ok(())
        });
    }

    /// Changes the draft, showing the reason if the change is refused.
    fn try_change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Draft) -> Result<(), String>,
    ) {
        if let Some(draft) = &mut self.draft {
            self.error = change(draft).err().map(SharedString::from);
            self.refresh(window, cx);
        }
    }

    /// Brings every control in line with the draft.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(draft) = &self.draft else {
            return;
        };
        let unsaved = draft.unsaved();
        self.model.update(cx, |model, _| model.keep_draft(unsaved));
        let model = self.model.read(cx);
        let config = draft.config();
        let strategies = Strategies {
            names: config.strategies.keys().map(SharedString::from).collect(),
            selected: draft.selected().to_owned().into(),
            default: (&config.default_strategy).into(),
            discharging: (&config.strategy_on_discharging).into(),
            charging: draft
                .current_name(&model.settings().charging_strategy)
                .to_owned()
                .into(),
        };
        let live_temp = model
            .state()
            .filter(|state| state.strategy == draft.selected())
            .map(|state| state.effective_temperature);

        self.sidebar
            .update(cx, |sidebar, cx| sidebar.show(strategies, cx));
        let Some(strategy) = draft.strategy() else {
            return;
        };
        self.chart.update(cx, |chart, cx| {
            chart.set_curve(strategy.speed_curve.clone(), cx);
            chart.set_live_temp(live_temp, cx);
        });
        for (field, value) in [
            (&self.update_frequency, strategy.fan_speed_update_frequency),
            (&self.moving_average, strategy.moving_average_interval),
        ] {
            field.update(cx, |field, cx| field.set_value(value, window, cx));
        }
    }

    fn fail(&mut self, error: String, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        cx.notify();
    }

    fn on_sidebar_event(
        &mut self,
        _: &Entity<Sidebar>,
        event: &SidebarEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SidebarEvent::Select(name) => {
                if let Some(draft) = &mut self.draft {
                    draft.select(name);
                    self.refresh(window, cx);
                }
            }
            SidebarEvent::Add => self.try_change(window, cx, Draft::add),
            SidebarEvent::Duplicate => self.try_change(window, cx, Draft::duplicate),
            SidebarEvent::Rename { from, to } => {
                self.try_change(window, cx, |draft| draft.rename(from, to));
            }
            SidebarEvent::Delete => {
                let charging = self.model.read(cx).settings().charging_strategy.clone();
                self.try_change(window, cx, |draft| draft.delete(&charging));
            }
            SidebarEvent::SetDefault => self.try_change(window, cx, Draft::set_default),
            SidebarEvent::SetDischarging => self.try_change(window, cx, Draft::set_discharging),
            SidebarEvent::ClearDischarging => self.try_change(window, cx, Draft::clear_discharging),
            SidebarEvent::SetCharging => {
                let Some(draft) = &self.draft else { return };
                match draft.selected_in_service().map(str::to_owned) {
                    Some(name) => self.set_charging(name, cx),
                    None => self.fail(
                        format!(
                            "Apply the configuration before using '{}' for charging",
                            draft.selected()
                        ),
                        cx,
                    ),
                }
            }
            SidebarEvent::ClearCharging => self.set_charging(String::new(), cx),
            SidebarEvent::Import => Self::import(window, cx),
            SidebarEvent::ExportSelected => self.export_selected(cx),
            SidebarEvent::ExportAll => {
                if let Some(draft) = &self.draft {
                    Self::save("fw-fanctrl-config", export_config(draft.config()), cx);
                }
            }
        }
    }

    fn set_charging(&self, name: String, cx: &mut Context<Self>) {
        let reply = self.model.update(cx, |model, cx| {
            model.update_settings(|settings| settings.charging_strategy = name, cx)
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = reply.await {
                let _ = this.update(cx, |this, cx| this.fail(error, cx));
            }
        })
        .detach();
    }

    fn import(window: &mut Window, cx: &mut Context<Self>) {
        let file = files::open(cx);
        cx.spawn_in(window, async move |this, cx| {
            let imported = match file.await {
                Ok(Some(text)) => parse_import(&text),
                Ok(None) => return,
                Err(error) => Err(error),
            };
            let _ = this.update_in(cx, |this, window, cx| match imported {
                Ok(payload) => this.change(window, cx, |draft| draft.import(payload)),
                Err(error) => this.fail(error, cx),
            });
        })
        .detach();
    }

    fn export_selected(&self, cx: &mut Context<Self>) {
        let Some(draft) = &self.draft else {
            return;
        };
        if let Some(strategy) = draft.strategy() {
            let contents = export_strategy(draft.selected(), strategy);
            Self::save(draft.selected(), contents, cx);
        }
    }

    fn save(name: &str, contents: String, cx: &mut Context<Self>) {
        let saved = files::save(name, contents, cx);
        cx.spawn(async move |this, cx| {
            if let Err(error) = saved.await {
                let _ = this.update(cx, |this, cx| this.fail(error, cx));
            }
        })
        .detach();
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        self.error = None;
        let request = Request::ApplyConfig(draft.start_apply());
        let reply = self.model.read(cx).request(request);
        cx.spawn_in(window, async move |this, cx| {
            let result = reply.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(draft) = &mut this.draft {
                    draft.finish_apply(result.is_ok());
                }
                if let Err(error) = result {
                    this.fail(error, cx);
                }
                this.sync(window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, Draft::revert);
    }
}

#[cfg(test)]
mod tests;

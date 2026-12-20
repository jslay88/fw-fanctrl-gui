//! Strategy list of the curve editor, with everything that can be done to it.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::Disableable;
use gpui_kit::{
    div, prelude::*, px, AnyElement, ClickEvent, Context, Entity, EventEmitter, FocusHandle,
    IntoElement, Render, Role, SharedString, Subscription, TestSupportExt, Window,
};

use super::theme::Palette;
use super::widgets::{button, focus_ring, hint};

/// Something the user asked for. Requests without a name are about the
/// selected strategy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarEvent {
    Select(SharedString),
    Add,
    Duplicate,
    Rename { from: SharedString, to: String },
    Delete,
    SetDefault,
    SetDischarging,
    ClearDischarging,
    SetCharging,
    ClearCharging,
    Import,
    ExportSelected,
    ExportAll,
}

/// What the sidebar displays. Roles are empty when no strategy has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Strategies {
    pub names: Vec<SharedString>,
    pub selected: SharedString,
    pub default: SharedString,
    pub discharging: SharedString,
    pub charging: SharedString,
}

/// The sidebar only reports requests; the host carries them out and passes the
/// outcome to [`Sidebar::show`].
///
/// Each strategy has the id `strategy-<name>`.
pub struct Sidebar {
    strategies: Strategies,
    rename: Option<Rename>,
    /// The last strategy clicked: a double click counts only on one strategy.
    clicked: SharedString,
    /// Where the keyboard continues after a rename.
    rename_button: FocusHandle,
}

struct Rename {
    strategy: SharedString,
    input: Entity<InputState>,
    _input_events: Subscription,
}

impl EventEmitter<SidebarEvent> for Sidebar {}

impl Sidebar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            strategies: Strategies::default(),
            rename: None,
            clicked: SharedString::default(),
            rename_button: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, strategies: Strategies, cx: &mut Context<Self>) {
        if self.strategies == strategies {
            return;
        }
        self.rename
            .take_if(|rename| !strategies.names.contains(&rename.strategy));
        self.strategies = strategies;
        cx.notify();
    }

    fn start_rename(
        &mut self,
        strategy: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(strategy.clone()));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.rename =
            Some(Rename {
                strategy,
                _input_events: cx.subscribe_in(&input, window, |this, _, event, window, cx| {
                    match event {
                        InputEvent::PressEnter { .. } => {
                            this.submit_rename(cx);
                            this.rename_button.focus(window, cx);
                        }
                        InputEvent::Blur => this.submit_rename(cx),
                        InputEvent::Change | InputEvent::Focus => {}
                    }
                }),
                input,
            });
        cx.notify();
    }

    fn submit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        let text = rename.input.read(cx).value();
        let to = text.trim();
        if !to.is_empty() && rename.strategy != to {
            cx.emit(SidebarEvent::Rename {
                to: to.to_owned(),
                from: rename.strategy,
            });
        }
        cx.notify();
    }

    fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rename = None;
        self.rename_button.focus(window, cx);
        cx.notify();
    }

    fn strategy(&self, name: &SharedString, cx: &mut Context<Self>) -> AnyElement {
        match &self.rename {
            Some(rename) if rename.strategy == *name => {
                Self::rename_field(&rename.input, cx).into_any_element()
            }
            _ => self.row(name, cx).into_any_element(),
        }
    }

    fn rename_field(input: &Entity<InputState>, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .h(px(32.))
            .w_full()
            .rounded_md()
            .border_1()
            .border_color(palette.line)
            .bg(palette.field)
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.cancel_rename(window, cx);
                cx.stop_propagation();
            }))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.submit_rename(cx)))
            .child(
                Input::new(input)
                    .id("rename-input")
                    .aria_label("Rename strategy")
                    .appearance(false)
                    .h_full()
                    .px_2()
                    .text_sm(),
            )
    }

    fn row(&self, name: &SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let selected = *name == self.strategies.selected;
        let roles = [
            (&self.strategies.default, "D", "Default strategy"),
            (&self.strategies.discharging, "B", "Discharging strategy"),
            (&self.strategies.charging, "C", "Charging strategy"),
        ]
        .into_iter()
        .filter(|(holder, ..)| *holder == name);
        let label = roles.clone().fold(name.to_string(), |label, (.., role)| {
            format!("{label}, {role}")
        });
        div()
            .id(SharedString::from(format!("strategy-{name}")))
            .role(Role::ListBoxOption)
            .aria_label(label)
            .aria_selected(selected)
            .tab_index(0)
            .focus_visible(|style| style.shadow(focus_ring(cx)))
            .test_support()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .rounded_md()
            .px_2()
            .py_1p5()
            .text_sm()
            .map(|row| {
                if selected {
                    row.bg(palette.accent).text_color(palette.on_accent)
                } else {
                    row.hover(|style| style.bg(palette.hover))
                }
            })
            .child(div().min_w_0().truncate().child(name.clone()))
            .child(
                div()
                    .ml_1()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .text_xs()
                    .opacity(0.8)
                    .children(roles.map(|(_, badge, role)| {
                        div()
                            .id(badge)
                            .test_support()
                            .tooltip(move |window, cx| Tooltip::new(role).build(window, cx))
                            .child(badge)
                    })),
            )
            .on_click(cx.listener({
                let name = name.clone();
                move |this, event: &ClickEvent, window, cx| {
                    let same = std::mem::replace(&mut this.clicked, name.clone()) == name;
                    if event.click_count() == 2 && same {
                        this.start_rename(name.clone(), window, cx);
                    } else {
                        cx.emit(SidebarEvent::Select(name.clone()));
                    }
                }
            }))
    }

    fn list_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .grid()
            .grid_cols(2)
            .gap_1p5()
            .child(request("new-strategy", "New", SidebarEvent::Add, cx))
            .child(request(
                "duplicate-strategy",
                "Duplicate",
                SidebarEvent::Duplicate,
                cx,
            ))
            .child(
                button("rename-strategy", "Rename")
                    .w_full()
                    .track_focus(&self.rename_button)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start_rename(this.strategies.selected.clone(), window, cx);
                    })),
            )
            .child(request("delete-strategy", "Delete", SidebarEvent::Delete, cx).danger())
    }

    fn role_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Strategies {
            selected,
            default,
            discharging,
            charging,
            ..
        } = &self.strategies;
        let buttons = [
            (
                "set-default",
                "Set as default",
                SidebarEvent::SetDefault,
                default == selected,
            ),
            (
                "set-battery",
                "Set for battery",
                SidebarEvent::SetDischarging,
                discharging == selected,
            ),
            (
                "clear-battery",
                "Clear battery strategy",
                SidebarEvent::ClearDischarging,
                discharging.is_empty(),
            ),
            (
                "set-charging",
                "Set for charging",
                SidebarEvent::SetCharging,
                charging == selected,
            ),
            (
                "clear-charging",
                "Clear charging strategy",
                SidebarEvent::ClearCharging,
                charging.is_empty(),
            ),
        ]
        .map(|(id, label, event, disabled)| request(id, label, event, cx).disabled(disabled));
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(buttons)
            .child(hint(
                "Charging assignment applies immediately; default and battery apply with the configuration.",
                cx,
            ))
    }

    fn file_buttons(cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(request("import", "Import...", SidebarEvent::Import, cx))
            .child(request(
                "export-selected",
                "Export selected",
                SidebarEvent::ExportSelected,
                cx,
            ))
            .child(request(
                "export-all",
                "Export all",
                SidebarEvent::ExportAll,
                cx,
            ))
            .child(hint(
                "Imports are added to the draft; apply the configuration to save them.",
                cx,
            ))
    }
}

/// A full-width button that emits `event`.
fn request(
    id: &'static str,
    label: &'static str,
    event: SidebarEvent,
    cx: &mut Context<Sidebar>,
) -> Button {
    button(id, label)
        .w_full()
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(224.))
            .gap_3()
            .child(
                div()
                    .id("strategies")
                    .role(Role::ListBox)
                    .aria_label("Strategies")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(
                        self.strategies
                            .names
                            .iter()
                            .map(|name| self.strategy(name, cx))
                            .collect::<Vec<_>>(),
                    ),
            )
            .child(self.list_buttons(cx))
            .child(self.role_buttons(cx))
            .child(Self::file_buttons(cx))
    }
}

#[cfg(test)]
mod tests;

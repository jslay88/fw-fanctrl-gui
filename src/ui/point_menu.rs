//! Precise-entry popup for a curve point.

use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::Disableable;
use gpui_kit::{
    div, prelude::*, px, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, Pixels, Render, Role, Size, Subscription, TestSupportExt, Window,
};

use super::controls::{NumberChanged, NumberField};
use super::theme::Palette;
use super::widgets::button;
use crate::curve::{MAX_SPEED, MAX_TEMP};
use crate::models::CurvePoint;

/// Rendered size, for keeping the menu inside its surroundings.
pub const MENU_SIZE: Size<Pixels> = Size {
    width: px(176.),
    height: px(130.),
};

/// Every event means the menu is done and should be closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointMenuEvent {
    Set { temp: u32, speed: u32 },
    Delete,
    Dismiss,
}

/// Edits one curve point. Enter submits; Escape and clicks outside dismiss.
pub struct PointMenu {
    temp: u32,
    speed: u32,
    can_delete: bool,
    temp_field: Entity<NumberField>,
    speed_field: Entity<NumberField>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<PointMenuEvent> for PointMenu {}

impl PointMenu {
    pub fn new(
        point: CurvePoint,
        can_delete: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (temp, speed) = (u32::from(point.temp), u32::from(point.speed));
        let mut field = |id, label, max: u8, value| {
            cx.new(|cx| NumberField::new(id, label, 0..=u32::from(max), 1, Some(value), window, cx))
        };
        let temp_field = field("point-temp", "Point temperature", MAX_TEMP, temp);
        let speed_field = field("point-speed", "Point speed", MAX_SPEED, speed);
        let subscriptions = [
            cx.subscribe(&temp_field, |this, _, &NumberChanged(value), _| {
                this.temp = value.unwrap_or(this.temp);
            }),
            cx.subscribe(&speed_field, |this, _, &NumberChanged(value), _| {
                this.speed = value.unwrap_or(this.speed);
            }),
            // Wherever the focus is.
            cx.observe_keystrokes(|_, event, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.emit(PointMenuEvent::Dismiss);
                }
            }),
        ];
        Self {
            temp,
            speed,
            can_delete,
            temp_field,
            speed_field,
            _subscriptions: subscriptions,
        }
    }

    fn submit(&self, cx: &mut Context<Self>) {
        cx.emit(PointMenuEvent::Set {
            temp: self.temp,
            speed: self.speed,
        });
    }
}

impl Focusable for PointMenu {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.temp_field.focus_handle(cx)
    }
}

impl Render for PointMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let row = |label: &'static str, field: &Entity<NumberField>| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .text_xs()
                .text_color(palette.label)
                .child(label)
                .child(
                    div()
                        .w(px(80.))
                        .text_color(palette.foreground)
                        .child(field.clone()),
                )
        };
        div()
            .id("point-menu")
            .role(Role::Dialog)
            .aria_label("Edit curve point")
            .test_support()
            .occlude()
            .flex()
            .flex_col()
            .gap_2()
            .w(MENU_SIZE.width)
            .h(MENU_SIZE.height)
            .rounded_lg()
            .border_1()
            .border_color(palette.field_border)
            .bg(palette.field)
            .p_2()
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(PointMenuEvent::Dismiss)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "enter" {
                            this.submit(cx);
                        }
                    }))
                    .child(row("Temp (\u{b0}C)", &self.temp_field))
                    .child(row("Speed (%)", &self.speed_field)),
            )
            .child(
                div()
                    .flex()
                    .gap_1p5()
                    .child(
                        button("point-set", "Set")
                            .primary()
                            .flex_grow_1()
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                    )
                    .child(
                        button("point-delete", "Delete")
                            .danger()
                            .disabled(!self.can_delete)
                            .flex_grow_1()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PointMenuEvent::Delete))),
                    ),
            )
    }
}

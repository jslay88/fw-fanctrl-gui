//! Whole-number input with stepper buttons.

use std::ops::RangeInclusive;

use gpui_kit::base::{Button as StepButton, NumberInput};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, IconName, Sizable, Size};
use gpui_kit::{
    div, prelude::*, px, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    Render, SharedString, Subscription, TestSupportExt, Window,
};

use crate::ui::theme::Palette;

/// The user committed a new value; `None` means an optional field was cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberChanged(pub Option<u32>);

/// A digits-only field that commits valid input, clamped to its range, as it
/// is typed. The text stays exactly as typed until the field loses focus, then
/// falls back to the committed value.
///
/// Fills the width of its parent. The text input has the given id; the
/// `increment` and `decrement` buttons are scoped under `<id>-field`.
pub struct NumberField {
    id: &'static str,
    label: &'static str,
    range: RangeInclusive<u32>,
    optional: bool,
    disabled: bool,
    value: Option<u32>,
    /// The text was edited since the field gained focus.
    editing: bool,
    input: Entity<InputState>,
    _input_events: Subscription,
}

impl EventEmitter<NumberChanged> for NumberField {}

impl NumberField {
    pub fn new(
        id: &'static str,
        label: &'static str,
        range: RangeInclusive<u32>,
        step: u32,
        value: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .validate(|text, _| text.bytes().all(|byte| byte.is_ascii_digit()))
                .min(f64::from(*range.start()))
                .max(f64::from(*range.end()))
                .step(f64::from(step))
                .default_value(text_for(value))
        });
        Self {
            id,
            label,
            range,
            optional: false,
            disabled: false,
            value,
            editing: false,
            _input_events: cx.subscribe_in(&input, window, Self::on_input_event),
            input,
        }
    }

    /// Lets the field be cleared, which emits [`NumberChanged`] with `None`.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Shows `value` without emitting. While the user is editing, their text
    /// stays and the value takes effect once they leave the field.
    pub fn set_value(&mut self, value: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        if self.value == value {
            return;
        }
        self.value = value;
        if !self.editing {
            self.show_value(window, cx);
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            cx.notify();
        }
    }

    fn show_value(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            input.set_value(text_for(self.value), window, cx);
        });
    }

    fn finish_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = false;
        self.show_value(window, cx);
    }

    fn on_input_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            // The input clamps its own text as focus leaves; that is not an edit.
            InputEvent::Change if input.focus_handle(cx).is_focused(window) => {
                self.editing = true;
                self.commit(&input.read(cx).value(), cx);
            }
            InputEvent::Blur => self.finish_editing(window, cx),
            _ => {}
        }
    }

    fn commit(&mut self, text: &str, cx: &mut Context<Self>) {
        let value = if text.is_empty() {
            if !self.optional {
                return;
            }
            None
        } else {
            // Only digits get this far, so parsing fails on overflow alone.
            let number = text.parse().unwrap_or(u32::MAX);
            Some(number.clamp(*self.range.start(), *self.range.end()))
        };
        if self.value != value {
            self.value = value;
            cx.emit(NumberChanged(value));
        }
    }
}

fn text_for(value: Option<u32>) -> String {
    value.map_or_default(|value| value.to_string())
}

impl Focusable for NumberField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for NumberField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focused = self.input.focus_handle(cx).is_focused(window) && !self.disabled;
        let step_button = move |button: StepButton, label: &'static str, icon: IconName| {
            button
                .accessibility_label(label)
                .w(px(16.))
                .text_color(palette.label)
                .hover(move |style| style.bg(palette.button_hover))
                .child(Icon::new(icon).with_size(px(10.)))
        };
        div()
            .id(SharedString::from(format!("{}-field", self.id)))
            .test_support()
            .w_full()
            .h(px(32.))
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(if focused {
                palette.line
            } else {
                palette.field_border
            })
            .bg(palette.field)
            .when(self.disabled, |field| field.opacity(0.6))
            .when(focused, |field| {
                field.on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    this.finish_editing(window, cx);
                    window.blur(cx);
                }))
            })
            .child(
                NumberInput::new(&self.input)
                    .controls_right()
                    .disabled(self.disabled)
                    .accessibility_label(self.label)
                    .size_full()
                    .pr_1()
                    .increment_button(move |button| {
                        step_button(button, "Increase", IconName::ChevronUp)
                            .mt(px(5.))
                            .rounded_t_sm()
                            .bg(palette.button)
                    })
                    .decrement_button(move |button| {
                        step_button(button, "Decrease", IconName::ChevronDown)
                            .mb(px(5.))
                            .rounded_b_sm()
                            .bg(palette.button)
                    })
                    .input(
                        Input::new(&self.input)
                            .id(self.id)
                            .aria_label(self.label)
                            .appearance(false)
                            .with_size(Size::Medium)
                            .h_full()
                            .px_2()
                            .text_sm()
                            .disabled(self.disabled),
                    ),
            )
    }
}

#[cfg(test)]
mod tests;

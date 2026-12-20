//! Dropdown for choosing one of a list of strings.

use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::base::{ElementExt, Popup, Select};
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::{
    div, prelude::*, px, Context, EventEmitter, FocusHandle, FontWeight, IntoElement, Pixels,
    Render, Role, ScrollHandle, SharedString, Subscription, TestSupportExt, Window,
};

use crate::ui::theme::Palette;

const MIN_WIDTH: Pixels = px(160.);
const MENU_MAX_HEIGHT: Pixels = px(256.);

/// The user chose the option with this value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked(pub SharedString);

/// A select box at least 160px wide. A choice shows right away; the host
/// confirms or reverts it with its next [`Picker::set_options`].
///
/// The options of an open menu have the ids `<id>-<index>`.
pub struct Picker {
    id: &'static str,
    label: &'static str,
    /// `(value, label)` pairs.
    options: Vec<(SharedString, SharedString)>,
    selected: SharedString,
    disabled: bool,
    open: bool,
    /// Index of the option the mouse or keyboard is on while open.
    highlighted: usize,
    width: Pixels,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _blur: Subscription,
}

impl EventEmitter<Picked> for Picker {}

impl Picker {
    pub fn new(
        id: &'static str,
        label: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        Self {
            id,
            label,
            options: Vec::new(),
            selected: SharedString::default(),
            disabled: false,
            open: false,
            highlighted: 0,
            width: MIN_WIDTH,
            _blur: cx.on_blur(&focus, window, |this, _, cx| this.set_open(false, cx)),
            focus,
            scroll: ScrollHandle::new(),
        }
    }

    /// Replaces the `(value, label)` options and the selected value. Does
    /// nothing when both are unchanged; an open menu stays open and keeps its
    /// highlighted option.
    pub fn set_options(
        &mut self,
        options: Vec<(SharedString, SharedString)>,
        selected: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.options == options && self.selected == selected {
            return;
        }
        let highlighted = self.options.get(self.highlighted).map(|(value, _)| value);
        self.highlighted = options
            .iter()
            .position(|(value, _)| Some(value) == highlighted)
            .unwrap_or(0);
        self.options = options;
        self.selected = selected.to_owned().into();
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.open = false;
            cx.notify();
        }
    }

    fn selected_index(&self) -> Option<usize> {
        self.options
            .iter()
            .position(|(value, _)| *value == self.selected)
    }

    fn selected_label(&self) -> SharedString {
        self.selected_index()
            .map_or_default(|index| self.options[index].1.clone())
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        self.open = open;
        if open {
            self.highlight(self.selected_index().unwrap_or(0), cx);
        }
        cx.notify();
    }

    fn highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        self.highlighted = index;
        self.scroll.scroll_to_item(index);
        cx.notify();
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        self.set_open(false, cx);
        if let Some((value, _)) = self.options.get(index) {
            self.selected = value.clone();
            cx.emit(Picked(value.clone()));
        }
    }

    fn trigger(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focus_visible = self.focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id("trigger")
            .flex()
            .h(px(32.))
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .rounded_md()
            .border_1()
            .border_color(if focus_visible {
                palette.line
            } else {
                palette.field_border
            })
            .bg(palette.field)
            .px_2()
            .text_sm()
            .whitespace_nowrap()
            .child(self.selected_label())
            .child(
                Icon::new(IconName::ChevronDown)
                    .with_size(px(16.))
                    .text_color(palette.muted),
            )
            // While open, a press on the trigger counts as outside the menu
            // and closes it; a click handler would open it again.
            .when(!self.open && !self.disabled, |trigger| {
                trigger.on_click(cx.listener(|this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_open(true, cx);
                }))
            })
    }

    fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let selected = self.selected_index();
        let options = self.options.iter().enumerate().map(|(index, (_, label))| {
            div()
                .id(SharedString::from(format!("{}-{index}", self.id)))
                .role(Role::ListBoxOption)
                .aria_label(label.clone())
                .aria_selected(Some(index) == selected)
                .test_support()
                .flex_none()
                .px_2()
                .py_1()
                .whitespace_nowrap()
                .map(|option| {
                    if index == self.highlighted {
                        option
                            .bg(palette.accent_hover)
                            .text_color(palette.on_accent)
                    } else if Some(index) == selected {
                        option
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.accent_text)
                    } else {
                        option
                    }
                })
                .child(label.clone())
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.highlighted = index;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)))
        });
        div()
            .id("menu")
            .role(Role::ListBox)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .min_w(self.width)
            .max_h(MENU_MAX_HEIGHT)
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .rounded_md()
            .border_1()
            .border_color(palette.field_border)
            .bg(palette.field)
            .shadow_lg()
            .py_1()
            .text_sm()
            .text_color(palette.foreground)
            .children(options)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.set_open(false, cx)))
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = cx.weak_entity();
        let confirming = cx.weak_entity();
        let measured = cx.weak_entity();
        let mut popup = Popup::new("popup", self.trigger(window, cx)).offset(px(4.));
        if self.open {
            popup = popup.content(self.menu(cx));
        }
        div()
            // Arrow keys move within an open menu and otherwise open it, which
            // the select root does itself.
            .capture_action(cx.listener(|this, _: &SelectDown, _, cx| {
                if this.open {
                    cx.stop_propagation();
                    let last = this.options.len().saturating_sub(1);
                    this.highlight((this.highlighted + 1).min(last), cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &SelectUp, _, cx| {
                if this.open {
                    cx.stop_propagation();
                    this.highlight(this.highlighted.saturating_sub(1), cx);
                }
            }))
            .min_w(MIN_WIDTH)
            .flex_none()
            .child(
                Select::new(self.id)
                    .open(self.open)
                    .disabled(self.disabled)
                    .focus_handle(&self.focus)
                    .accessibility_label(self.label)
                    .accessibility_value(self.selected_label())
                    .on_open_change(move |open, _, cx| {
                        let _ = picker.update(cx, |this, cx| this.set_open(open, cx));
                    })
                    .on_confirm(move |_, cx| {
                        let _ = confirming.update(cx, |this, cx| this.pick(this.highlighted, cx));
                    })
                    .w_full()
                    .rounded_md()
                    .when(self.disabled, |select| select.opacity(0.6))
                    .child(popup),
            )
            .on_prepaint(move |bounds, _, cx| {
                let _ = measured.update(cx, |this, _| this.width = bounds.size.width);
            })
    }
}

#[cfg(test)]
mod tests;

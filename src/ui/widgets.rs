//! Small shared building blocks, styled like the rest of the app.

use gpui_kit::base::{box_shadow, Checkbox, CheckboxState};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::{
    div, prelude::*, px, rgb, App, BoxShadow, Div, ElementId, FontWeight, Hsla, SharedString,
    Stateful, Window,
};

use super::theme::Palette;

/// Neutral button; chain `.primary()`, `.danger()`, or `.ghost()` to restyle.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).secondary().label(label).h(px(32.)).px_3()
}

/// Checkbox with a clickable text label. The handler receives the new state,
/// so `cx.listener(|this, checked: &bool, window, cx| ..)` fits.
pub fn checkbox(
    id: &'static str,
    label: &'static str,
    checked: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let palette = Palette::of(cx);
    let focus = window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let focus_visible = focus.is_focused(window) && window.last_input_was_keyboard();
    let (border, background) = if checked {
        (palette.accent_hover, palette.accent_hover)
    } else {
        (palette.checkbox_border, palette.field)
    };
    Checkbox::new(id)
        .checked(checked)
        .disabled(disabled)
        .track_focus(&focus)
        .accessibility_label(label)
        .on_change(move |state, _, window, cx| {
            on_change(&(state == CheckboxState::Checked), window, cx);
        })
        .flex()
        .items_center()
        .gap_3()
        .text_sm()
        .child(
            div()
                .flex()
                .size_4()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded_sm()
                .border_1()
                .border_color(border)
                .bg(background)
                .when(disabled, |indicator| indicator.opacity(0.5))
                .when(focus_visible, |indicator| indicator.shadow(focus_ring(cx)))
                .when(checked, |indicator| {
                    indicator.child(
                        Icon::new(IconName::Check)
                            .with_size(px(12.))
                            .text_color(palette.on_accent),
                    )
                }),
        )
        .child(label)
}

/// Outline marking keyboard focus on custom-drawn controls, set off from the
/// control by a pixel of background.
pub fn focus_ring(cx: &App) -> Vec<BoxShadow> {
    let palette = Palette::of(cx);
    vec![
        box_shadow(0., 0., 0., px(3.), palette.accent_hover),
        box_shadow(0., 0., 0., px(1.), palette.background),
    ]
}

/// Rounded panel with an optional heading; add content with `.child(..)`.
pub fn card(title: Option<&'static str>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .flex()
        .flex_col()
        .rounded_xl()
        .border_1()
        .border_color(palette.border)
        .bg(palette.card)
        .p_4()
        .when_some(title, |card, title| {
            card.child(
                div()
                    .mb_3()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.muted)
                    .child(title.to_uppercase()),
            )
        })
}

/// Extra-small secondary text.
pub fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(Palette::of(cx).muted)
        .child(text.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Warning,
    Error,
}

/// Full-width notice; add content with `.child(..)`.
pub fn banner(id: impl Into<ElementId>, tone: Tone, cx: &App) -> Stateful<Div> {
    let dark = gpui_kit::component::theme::Theme::global(cx).is_dark();
    let (border, background, text) = match (tone, dark) {
        (Tone::Warning, false) => (0x00fc_d34d, 0x00ff_fbeb, 0x0078_350f),
        (Tone::Warning, true) => (0x00b4_5309, 0x0045_1a03, 0x00fd_e68a),
        (Tone::Error, false) => (0x00fc_a5a5, 0x00fe_f2f2, 0x007f_1d1d),
        (Tone::Error, true) => (0x0099_1b1b, 0x0045_0a0a, 0x00fe_caca),
    };
    let color = |value| Hsla::from(rgb(value));
    div()
        .id(id)
        .role(gpui_kit::Role::Alert)
        .rounded_lg()
        .border_1()
        .border_color(color(border))
        .bg(color(background))
        .text_color(color(text))
        .px_3()
        .py_2()
        .text_sm()
}

/// Underlined text that opens `url` in the browser.
pub fn link(
    id: impl Into<ElementId>,
    url: &'static str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    // The accent is the same in both themes.
    let ring = box_shadow(0., 0., 0., px(2.), Palette::light().accent_hover);
    div()
        .id(id)
        .role(gpui_kit::Role::Link)
        .aria_label(label.clone())
        .tab_index(0)
        .rounded_sm()
        .focus_visible(|style| style.shadow(vec![ring]))
        .underline()
        .cursor_pointer()
        .child(label)
        .on_click(move |_, _, cx| cx.open_url(url))
}

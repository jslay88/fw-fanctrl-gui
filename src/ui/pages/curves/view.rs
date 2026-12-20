//! Layout of the fan curve page.

use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::Disableable;
use gpui_kit::{
    div, prelude::*, px, Context, Entity, Focusable, IntoElement, Render, TestSupportExt, Window,
};

use super::draft::Draft;
use super::CurvesPage;
use crate::curve::curve_warnings;
use crate::models::CurvePoint;
use crate::ui::controls::NumberField;
use crate::ui::theme::Palette;
use crate::ui::widgets::{banner, button, card, hint, Tone};

impl Render for CurvesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div().flex().flex_col().gap_3();
        let Some((draft, strategy)) = self
            .draft
            .as_ref()
            .and_then(|draft| Some((draft, draft.strategy()?)))
        else {
            return page.child(
                card(None, cx).id("waiting").test_support().child(
                    div()
                        .text_sm()
                        .text_color(Palette::of(cx).muted)
                        .child("Waiting for the fw-fanctrl service configuration..."),
                ),
            );
        };
        let chart = card(None, cx)
            .child(self.chart.clone())
            .child(
                hint(
                    "Drag points to shape the curve. Double-click the chart to add a point; right-click a point to type exact values or delete it.",
                    cx,
                )
                .mt_1(),
            );
        page.children(self.banners(draft, cx)).child(
            div().flex().gap_4().child(self.sidebar.clone()).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    // Beside the list, so that selecting a strategy does
                    // not move the list under the pointer.
                    .children(Self::warnings(&strategy.speed_curve, cx))
                    .child(chart)
                    .child(self.settings(cx))
                    .child(Self::apply_bar(draft, cx)),
            ),
        )
    }
}

impl CurvesPage {
    fn banners(&self, draft: &Draft, cx: &mut Context<Self>) -> Vec<impl IntoElement> {
        const CHANGED: &str = "The configuration changed outside this editor.";
        let changed = (draft.is_dirty() && draft.changed_outside()).then(|| {
            banner("changed-outside", Tone::Warning, cx)
                .aria_label(CHANGED)
                .test_support()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_1()
                .child(CHANGED)
                .child(
                    button("reload", "Discard my edits and reload")
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| this.revert(window, cx))),
                )
        });
        let error = self.error.clone().map(|error| {
            banner("curves-error", Tone::Error, cx)
                .aria_label(error.clone())
                .test_support()
                .child(error)
        });
        changed.into_iter().chain(error).collect()
    }

    fn warnings(curve: &[CurvePoint], cx: &mut Context<Self>) -> Vec<impl IntoElement> {
        curve_warnings(curve)
            .into_iter()
            .enumerate()
            .map(|(index, warning)| {
                banner(("curve-warning", index), Tone::Warning, cx)
                    .aria_label(warning.clone())
                    .test_support()
                    .child(warning)
            })
            .collect()
    }

    fn settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label_color = Palette::of(cx).label;
        let row = |id: &'static str, label: &'static str, field: &Entity<NumberField>| {
            let focus = field.focus_handle(cx);
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .child(
                    div()
                        .id(id)
                        .w(px(176.))
                        .text_color(label_color)
                        .child(label)
                        .on_click(move |_, window, cx| focus.focus(window, cx)),
                )
                .child(div().w(px(96.)).child(field.clone()))
        };
        card(Some("Strategy settings"), cx).child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(row(
                    "update-frequency-label",
                    "Update frequency (s)",
                    &self.update_frequency,
                ))
                .child(row(
                    "moving-average-label",
                    "Moving average window (s)",
                    &self.moving_average,
                )),
        )
    }

    fn apply_bar(draft: &Draft, cx: &mut Context<Self>) -> impl IntoElement {
        let applying = draft.is_applying();
        let idle = !draft.is_dirty() || applying;
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                button(
                    "apply",
                    if applying {
                        "Applying..."
                    } else {
                        "Apply configuration"
                    },
                )
                .when(!idle, ButtonVariants::primary)
                .disabled(idle)
                .on_click(cx.listener(|this, _, window, cx| this.apply(window, cx))),
            )
            .child(
                button("revert", "Revert")
                    .disabled(idle)
                    .on_click(cx.listener(|this, _, window, cx| this.revert(window, cx))),
            )
            .when(draft.is_dirty(), |bar| {
                bar.child(hint("Unsaved changes", cx).id("unsaved").test_support())
            })
    }
}

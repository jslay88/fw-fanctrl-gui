//! Interactive fan curve chart.
//!
//! Drag points to move them, double-click the plot to add one, double-click a
//! point to remove it, and right-click a point to type exact values.

mod geometry;
mod plot;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    canvas, div, prelude::*, relative, ClickEvent, Context, CursorStyle, DefiniteLength, Entity,
    EventEmitter, Focusable, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Render, Role, SharedString, Subscription, TestSupportExt, Window,
};

use super::point_menu::{PointMenu, PointMenuEvent, MENU_SIZE};
use super::theme::Palette;
use crate::curve::{add_point, move_point, remove_point, set_point};
use crate::models::CurvePoint;
use geometry::{position_of, Viewport, VIEW_HEIGHT, VIEW_WIDTH};
use plot::{paint_dot, Plot};

const POINT_RADIUS: f64 = 8.;

/// How far the pointer may drift during a double-click.
const CLICK_DISTANCE: f64 = 5.;

/// The user changed the curve; carries the whole new curve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurveEdited(pub Vec<CurvePoint>);

/// Fills the width of its parent at a fixed aspect ratio.
pub struct CurveChart {
    curve: Vec<CurvePoint>,
    live_temp: Option<f64>,
    /// Where the chart was last drawn.
    viewport: Viewport,
    drag: Option<Drag>,
    menu: Option<OpenMenu>,
}

#[derive(Clone, Copy)]
struct Drag {
    index: usize,
    pressed_at: Point<Pixels>,
}

struct OpenMenu {
    view: Entity<PointMenu>,
    offset: Point<Pixels>,
    _events: Subscription,
}

impl EventEmitter<CurveEdited> for CurveChart {}

impl CurveChart {
    pub fn new(curve: Vec<CurvePoint>, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            curve,
            live_temp: None,
            viewport: Viewport::default(),
            drag: None,
            menu: None,
        }
    }

    /// Shows another curve without emitting, ending any edit in progress.
    pub fn set_curve(&mut self, curve: Vec<CurvePoint>, cx: &mut Context<Self>) {
        if self.curve != curve {
            self.curve = curve;
            self.drag = None;
            self.menu = None;
            cx.notify();
        }
    }

    /// Places the live marker; `None` hides it.
    pub fn set_live_temp(&mut self, temp: Option<f64>, cx: &mut Context<Self>) {
        if self.live_temp != temp {
            self.live_temp = temp;
            cx.notify();
        }
    }

    fn edit(&mut self, curve: Vec<CurvePoint>, cx: &mut Context<Self>) {
        if self.curve != curve {
            self.curve.clone_from(&curve);
            cx.emit(CurveEdited(curve));
            cx.notify();
        }
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else {
            return;
        };
        cx.stop_propagation();
        if event.dragging() {
            let (temp, speed) = self.viewport.values_at(event.position);
            self.edit(move_point(&self.curve, drag.index, temp, speed), cx);
        } else {
            // The button was released where the window could not see it.
            self.drag = None;
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left {
            return;
        }
        let Some(drag) = self.drag.take() else {
            return;
        };
        let distance = (event.position - drag.pressed_at).magnitude();
        if is_double_click(event.click_count) && distance <= CLICK_DISTANCE {
            self.edit(remove_point(&self.curve, drag.index), cx);
        }
        cx.notify();
    }

    fn on_plot_click(&mut self, event: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if is_double_click(event.click_count()) {
            let (temp, speed) = self.viewport.values_at(event.position());
            self.edit(add_point(&self.curve, temp, speed), cx);
        }
    }

    fn open_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let point = self.curve[index];
        let can_delete = self.curve.len() > 1;
        let view = cx.new(|cx| PointMenu::new(point, can_delete, window, cx));
        view.focus_handle(cx).focus(window, cx);
        let events = cx.subscribe(&view, move |this, _, event: &PointMenuEvent, cx| {
            this.menu = None;
            match *event {
                PointMenuEvent::Set { temp, speed } => {
                    let (temp, speed) = (f64::from(temp), f64::from(speed));
                    this.edit(set_point(&this.curve, index, temp, speed), cx);
                }
                PointMenuEvent::Delete => this.edit(remove_point(&this.curve, index), cx),
                PointMenuEvent::Dismiss => {}
            }
            cx.notify();
        });
        self.menu = Some(OpenMenu {
            view,
            offset: self.viewport.popup_offset(position, MENU_SIZE),
            _events: events,
        });
        cx.notify();
    }

    /// The painted layer. It also follows the pointer for the whole window, so
    /// a drag continues outside the chart.
    fn plot(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let plot = Plot {
            curve: self.curve.clone(),
            live_temp: self.live_temp,
        };
        let dragging = self.drag.is_some();
        let chart = cx.entity();
        let drawn = chart.clone();
        canvas(
            move |bounds, _, cx| {
                let viewport = Viewport { bounds };
                drawn.update(cx, |chart, _| chart.viewport = viewport);
                viewport
            },
            move |_, viewport, window, cx| {
                plot.paint(viewport, window, cx);
                if dragging {
                    window.set_window_cursor_style(CursorStyle::OpenHand);
                }
                let moved = chart.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        moved.update(cx, |chart, cx| chart.on_mouse_move(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.capture() {
                        chart.update(cx, |chart, cx| chart.on_mouse_up(event, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn handle(
        &self,
        index: usize,
        point: CurvePoint,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let position = position_of(point);
        let label = SharedString::from(format!("{}\u{b0}C - {}%", point.temp, point.speed));
        let chart = cx.entity();
        let dot = canvas(
            |_, _, _| {},
            move |_, (), window, cx| {
                let viewport = chart.read(cx).viewport;
                let color = window.text_style().color;
                paint_dot(viewport, position, POINT_RADIUS, color, window);
            },
        )
        .size_full();
        let dragged = self.drag.is_some_and(|drag| drag.index == index);
        div()
            .id(SharedString::from(format!("curve-point-{index}")))
            .role(Role::GraphicsSymbol)
            .aria_label(label.clone())
            .test_support()
            .absolute()
            .left(fraction(position.x - POINT_RADIUS, VIEW_WIDTH))
            .top(fraction(position.y - POINT_RADIUS, VIEW_HEIGHT))
            .w(fraction(POINT_RADIUS * 2., VIEW_WIDTH))
            .h(fraction(POINT_RADIUS * 2., VIEW_HEIGHT))
            .text_color(if dragged {
                palette.point_hover
            } else {
                palette.point
            })
            .hover(|style| style.text_color(palette.point_hover))
            .cursor_grab()
            .when(self.drag.is_none() && self.menu.is_none(), |handle| {
                handle.tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            })
            .child(dot)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.drag = Some(Drag {
                        index,
                        pressed_at: event.position,
                    });
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(index, event.position, window, cx);
                }),
            )
    }
}

/// Clicks in quick succession keep counting up, so every second one completes a
/// double-click.
fn is_double_click(click_count: usize) -> bool {
    click_count > 0 && click_count.is_multiple_of(2)
}

fn fraction(part: f64, whole: f64) -> DefiniteLength {
    relative(Pixels::from(part / whole).as_f32())
}

impl Render for CurveChart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let handles: Vec<_> = self
            .curve
            .iter()
            .enumerate()
            .map(|(index, &point)| self.handle(index, point, cx))
            .collect();
        div()
            .id("curve-chart")
            .role(Role::GraphicsObject)
            .aria_label("Fan curve editor")
            .test_support()
            .relative()
            .flex_none()
            .w_full()
            .aspect_ratio(Pixels::from(VIEW_WIDTH / VIEW_HEIGHT).as_f32())
            .on_click(cx.listener(Self::on_plot_click))
            .child(self.plot(cx))
            .children(handles)
            .children(self.menu.as_ref().map(|menu| {
                div()
                    .absolute()
                    .left(menu.offset.x)
                    .top(menu.offset.y)
                    .child(menu.view.clone())
            }))
    }
}

#[cfg(test)]
mod tests;

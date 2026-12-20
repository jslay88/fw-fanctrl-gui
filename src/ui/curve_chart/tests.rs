use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::test::{ClickOptions, TestEventExt, TestWindowExt};
use gpui_kit::{
    div, point, prelude::*, px, AppContext, Context, Entity, IntoElement, MouseButton, Pixels,
    Point, Render, TestAppContext, Window, WindowHandle,
};

use super::geometry::{position_of, Viewport};
use super::{CurveChart, CurveEdited};
use crate::models::CurvePoint;
use crate::ui::testing::{self, act};

/// Lays the chart out off the window's corner at an uneven scale.
struct Host(Entity<CurveChart>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(50.))
            .child(div().w(px(800.)).child(self.0.clone()))
    }
}

type Edits = Rc<RefCell<Vec<Vec<CurvePoint>>>>;

struct Fixture {
    window: WindowHandle<Root>,
    chart: Entity<CurveChart>,
    edits: Edits,
}

fn points(points: &[(u8, u8)]) -> Vec<CurvePoint> {
    points
        .iter()
        .map(|&(temp, speed)| CurvePoint { temp, speed })
        .collect()
}

fn open(cx: &mut TestAppContext, curve: &[(u8, u8)]) -> Fixture {
    cx.update(gpui_kit::init);
    let mut chart = None;
    let (window, _) = testing::open(cx, |window, cx| {
        let entity = cx.new(|cx| CurveChart::new(points(curve), window, cx));
        chart = Some(entity.clone());
        cx.new(|_| Host(entity))
    });
    let chart = chart.expect("the window ran its builder");
    let edits = Edits::default();
    cx.update(|cx| {
        let edits = Rc::clone(&edits);
        cx.subscribe(&chart, move |_, event: &CurveEdited, _| {
            edits.borrow_mut().push(event.0.clone());
        })
        .detach();
    });
    Fixture {
        window,
        chart,
        edits,
    }
}

fn open_default(cx: &mut TestAppContext) -> Fixture {
    open(cx, &[(0, 0), (60, 20), (85, 100)])
}

impl Fixture {
    fn curve(&self, cx: &mut TestAppContext) -> Vec<CurvePoint> {
        self.chart.read_with(cx, |chart, _| chart.curve.clone())
    }

    fn act(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut gpui_kit::App)) {
        act(self.window, cx, action);
    }

    fn has(&self, cx: &mut TestAppContext, id: &'static str) -> bool {
        act(self.window, cx, |window, _| window.try_find(id).is_some())
    }

    /// Window position of a temperature and speed.
    fn position(&self, cx: &mut TestAppContext, temp: u8, speed: u8) -> Point<Pixels> {
        act(self.window, cx, |window, _| {
            let bounds = window.find("curve-chart").bounds();
            Viewport { bounds }.locate(position_of(CurvePoint { temp, speed }))
        })
    }

    fn press(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        self.act(cx, |window, cx| {
            window.pointer_down(position, MouseButton::Left, cx);
        });
    }

    fn drag_to(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        self.act(cx, |window, cx| {
            window.pointer_move(position, Some(MouseButton::Left), cx);
        });
    }

    fn release(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        self.act(cx, |window, cx| {
            window.pointer_up(position, MouseButton::Left, cx);
        });
    }

    fn type_into(&self, cx: &mut TestAppContext, id: &'static str, text: &str) {
        self.act(cx, |window, cx| {
            window.click(id, cx);
            window.press("secondary-a", cx);
            window.input(text, cx);
        });
    }
}

#[gpui_kit::test]
fn points_are_drawn_at_their_values(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    let expected = fixture.position(cx, 60, 20);
    let drawn = act(fixture.window, cx, |window, _| window.find("curve-point-1"));
    assert_eq!(drawn.label(), Some("60\u{b0}C - 20%"));
    assert!((drawn.bounds().center() - expected).magnitude() < 1.5);
    assert!(fixture.has(cx, "curve-point-2"));
    assert!(!fixture.has(cx, "curve-point-3"));
}

#[gpui_kit::test]
fn dragging_moves_a_point_until_release(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    let start = fixture.position(cx, 60, 20);
    let end = fixture.position(cx, 70, 40);

    fixture.press(cx, start);
    fixture.drag_to(cx, end);
    let moved = points(&[(0, 0), (70, 40), (85, 100)]);
    assert_eq!(*fixture.edits.borrow(), std::slice::from_ref(&moved));

    fixture.release(cx, end);
    let elsewhere = fixture.position(cx, 30, 70);
    fixture.act(cx, |window, cx| window.pointer_move(elsewhere, None, cx));
    assert_eq!(fixture.curve(cx), moved);
}

#[gpui_kit::test]
fn dragging_continues_outside_the_chart(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    let start = fixture.position(cx, 60, 20);
    fixture.press(cx, start);
    fixture.drag_to(cx, point(px(1100.), px(900.)));
    assert_eq!(fixture.curve(cx), points(&[(0, 0), (84, 0), (85, 100)]));

    let inside = fixture.position(cx, 50, 30);
    fixture.drag_to(cx, inside);
    assert_eq!(fixture.curve(cx), points(&[(0, 0), (50, 30), (85, 100)]));

    let outside = point(px(5.), px(5.));
    fixture.release(cx, outside);
    let other = fixture.position(cx, 20, 10);
    fixture.drag_to(cx, other);
    assert_eq!(fixture.curve(cx), points(&[(0, 0), (50, 30), (85, 100)]));
}

#[gpui_kit::test]
fn a_release_the_window_missed_ends_the_drag(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    let start = fixture.position(cx, 60, 20);
    let end = fixture.position(cx, 70, 40);
    fixture.press(cx, start);
    fixture.act(cx, |window, cx| window.pointer_move(end, None, cx));
    fixture.drag_to(cx, end);
    assert!(fixture.edits.borrow().is_empty());
}

#[gpui_kit::test]
fn double_clicking_the_plot_adds_a_point(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    let offset = fixture.position(cx, 30, 60) - point(px(50.), px(50.));
    fixture.act(cx, |window, cx| window.click_at("curve-chart", offset, cx));
    assert!(fixture.edits.borrow().is_empty());

    fixture.act(cx, |window, cx| {
        let options = ClickOptions::new().with_offset(offset).with_count(2);
        window.click_with_options("curve-chart", options, cx);
    });
    assert_eq!(
        *fixture.edits.borrow(),
        [points(&[(0, 0), (30, 60), (60, 20), (85, 100)])]
    );
}

#[gpui_kit::test]
fn double_clicking_twice_adds_and_removes_a_point(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    let offset = fixture.position(cx, 30, 60) - point(px(50.), px(50.));
    fixture.act(cx, |window, cx| {
        let options = ClickOptions::new().with_offset(offset).with_count(4);
        window.click_with_options("curve-chart", options, cx);
    });
    assert_eq!(fixture.edits.borrow().len(), 2);
    assert_eq!(fixture.curve(cx), points(&[(0, 0), (60, 20), (85, 100)]));
}

#[gpui_kit::test]
fn double_clicking_a_point_removes_it(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.double_click("curve-point-1", cx));
    assert_eq!(*fixture.edits.borrow(), [points(&[(0, 0), (85, 100)])]);

    fixture.act(cx, |window, cx| window.double_click("curve-point-1", cx));
    fixture.act(cx, |window, cx| window.double_click("curve-point-0", cx));
    assert_eq!(fixture.curve(cx), points(&[(0, 0)]));
}

#[gpui_kit::test]
fn the_menu_sets_exact_values(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    act(fixture.window, cx, |window, _| {
        assert_eq!(window.find("point-menu").label(), Some("Edit curve point"));
        assert_eq!(window.find("point-temp").value(), Some("60"));
        assert_eq!(window.find("point-speed").value(), Some("20"));
    });

    fixture.type_into(cx, "point-temp", "95");
    fixture.type_into(cx, "point-speed", "90");
    assert!(fixture.edits.borrow().is_empty());
    fixture.act(cx, |window, cx| window.click("point-set", cx));

    // The point crosses its neighbor, so the curve reorders.
    assert_eq!(
        *fixture.edits.borrow(),
        [points(&[(0, 0), (85, 100), (95, 90)])]
    );
    assert!(!fixture.has(cx, "point-menu"));
}

#[gpui_kit::test]
fn enter_submits_the_focused_menu(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    // The temperature has the focus from the start.
    fixture.act(cx, |window, cx| {
        window.press("secondary-a", cx);
        window.input("55", cx);
    });
    fixture.act(cx, |window, cx| window.press("enter", cx));
    assert_eq!(
        *fixture.edits.borrow(),
        [points(&[(0, 0), (55, 20), (85, 100)])]
    );
    assert!(!fixture.has(cx, "point-menu"));
}

#[gpui_kit::test]
fn the_menu_deletes_all_but_the_last_point(cx: &mut TestAppContext) {
    let fixture = open(cx, &[(40, 20), (80, 90)]);
    for _ in 0..2 {
        fixture.act(cx, |window, cx| window.right_click("curve-point-0", cx));
        fixture.act(cx, |window, cx| window.click("point-delete", cx));
    }
    assert_eq!(*fixture.edits.borrow(), [points(&[(80, 90)])]);
    // The disabled button left the menu open.
    assert!(fixture.has(cx, "point-menu"));
}

#[gpui_kit::test]
fn escape_closes_the_menu_without_changes(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    fixture.type_into(cx, "point-temp", "70");
    fixture.act(cx, |window, cx| window.press("escape", cx));
    assert!(!fixture.has(cx, "point-menu"));

    // Escape works even when nothing has the focus.
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    fixture.act(cx, Window::blur);
    fixture.act(cx, |window, cx| window.press("escape", cx));
    assert!(!fixture.has(cx, "point-menu"));
    assert!(fixture.edits.borrow().is_empty());
}

#[gpui_kit::test]
fn clicking_outside_closes_the_menu(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    // Clicks inside it reach neither the plot nor the points below.
    fixture.act(cx, |window, cx| window.double_click("point-menu", cx));
    assert!(fixture.has(cx, "point-menu"));

    let outside = fixture.position(cx, 10, 90);
    fixture.act(cx, |window, cx| window.drag(outside, outside, cx));
    assert!(!fixture.has(cx, "point-menu"));
    assert!(fixture.edits.borrow().is_empty());
}

#[gpui_kit::test]
fn right_clicking_another_point_moves_the_menu(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    fixture.act(cx, |window, cx| window.right_click("curve-point-0", cx));
    let temp = act(fixture.window, cx, |window, _| {
        window.find("point-temp").value().map(str::to_owned)
    });
    assert_eq!(temp.as_deref(), Some("0"));
}

#[gpui_kit::test]
fn the_menu_stays_inside_the_chart(cx: &mut TestAppContext) {
    let fixture = open(cx, &[(100, 0)]);
    fixture.act(cx, |window, cx| window.right_click("curve-point-0", cx));
    act(fixture.window, cx, |window, _| {
        let chart = window.find("curve-chart").bounds();
        let menu = window.find("point-menu").bounds();
        assert_eq!(menu.bottom_right(), chart.bottom_right());
    });
}

#[gpui_kit::test]
fn a_different_curve_ends_edits_in_progress(cx: &mut TestAppContext) {
    let fixture = open_default(cx);
    fixture.act(cx, |window, cx| window.right_click("curve-point-1", cx));
    let set = |cx: &mut TestAppContext, curve| {
        fixture
            .chart
            .update(cx, |chart, cx| chart.set_curve(curve, cx));
    };
    set(cx, points(&[(0, 0), (60, 20), (85, 100)]));
    assert!(fixture.has(cx, "point-menu"));
    set(cx, points(&[(10, 10), (90, 90)]));
    assert!(!fixture.has(cx, "point-menu"));

    let start = fixture.position(cx, 10, 10);
    let end = fixture.position(cx, 30, 30);
    fixture.press(cx, start);
    set(cx, points(&[(20, 20)]));
    fixture.drag_to(cx, end);
    assert_eq!(fixture.curve(cx), points(&[(20, 20)]));
    assert!(fixture.edits.borrow().is_empty());
}

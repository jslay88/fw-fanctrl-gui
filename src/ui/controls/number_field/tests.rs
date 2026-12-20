use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    div, prelude::*, px, AppContext, Context, Entity, IntoElement, Render, SharedString,
    TestAppContext, Window, WindowHandle,
};

use super::{NumberChanged, NumberField};
use crate::ui::testing::{self, act};

type Emitted = Rc<RefCell<Vec<Option<u32>>>>;

/// Lays the field out at its usual size next to empty space to click on.
struct Host(Entity<NumberField>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().w(px(112.)).child(self.0.clone()))
    }
}

/// A 10 to 99 field showing 50.
fn open(
    cx: &mut TestAppContext,
    configure: impl FnOnce(NumberField) -> NumberField,
) -> (WindowHandle<Root>, Entity<NumberField>, Emitted) {
    cx.update(gpui_kit::init);
    let mut field = None;
    let (window, _) = testing::open(cx, |window, cx| {
        let entity = cx.new(|cx| {
            configure(NumberField::new(
                "percent",
                "Percent",
                10..=99,
                5,
                Some(50),
                window,
                cx,
            ))
        });
        field = Some(entity.clone());
        cx.new(|_| Host(entity))
    });
    let field = field.expect("the window ran its builder");
    let emitted = Emitted::default();
    cx.update(|cx| {
        let emitted = Rc::clone(&emitted);
        cx.subscribe(&field, move |_, event: &NumberChanged, _| {
            emitted.borrow_mut().push(event.0);
        })
        .detach();
    });
    (window, field, emitted)
}

fn text(window: WindowHandle<Root>, cx: &mut TestAppContext) -> String {
    act(window, cx, |window, _| {
        window
            .find("percent")
            .value()
            .unwrap_or_default()
            .to_owned()
    })
}

fn replace_text(window: WindowHandle<Root>, cx: &mut TestAppContext, text: &str) {
    act(window, cx, |window, cx| {
        window.click("percent", cx);
        window.press("secondary-a", cx);
        window.press("backspace", cx);
    });
    for character in text.chars() {
        act(window, cx, |window, cx| {
            window.input(&character.to_string(), cx);
        });
    }
}

#[gpui_kit::test]
fn commits_clamped_values_while_showing_the_typed_text(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx, |field| field);

    replace_text(window, cx, "850");
    assert_eq!(*emitted.borrow(), [Some(10), Some(85), Some(99)]);
    assert_eq!(text(window, cx), "850");

    act(window, cx, Window::blur);
    assert_eq!(text(window, cx), "99");
    assert_eq!(emitted.borrow().len(), 3);
}

#[gpui_kit::test]
fn an_emptied_required_field_restores_its_value(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx, |field| field);

    replace_text(window, cx, "");
    assert_eq!(text(window, cx), "");

    // Clicking anywhere else leaves the field.
    act(window, cx, |window, cx| {
        window.drag(
            gpui_kit::point(px(600.), px(600.)),
            gpui_kit::point(px(600.), px(600.)),
            cx,
        );
    });
    assert_eq!(text(window, cx), "50");
    assert!(emitted.borrow().is_empty());
}

#[gpui_kit::test]
fn an_optional_field_can_be_cleared(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx, NumberField::optional);

    replace_text(window, cx, "");
    act(window, cx, Window::blur);
    assert_eq!(*emitted.borrow(), [None]);
    assert_eq!(text(window, cx), "");
}

#[gpui_kit::test]
fn rejects_everything_but_digits(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx, |field| field);

    replace_text(window, cx, "-4.2e");
    assert_eq!(text(window, cx), "42");
    assert_eq!(*emitted.borrow(), [Some(10), Some(42)]);
}

#[gpui_kit::test]
fn buttons_and_arrow_keys_step_within_the_range(cx: &mut TestAppContext) {
    let (window, field, emitted) = open(cx, |field| field);

    act(window, cx, |window, cx| {
        let field = SharedString::from("percent-field");
        window.within(field).click("increment", cx);
    });
    act(window, cx, |window, cx| window.press("down", cx));
    act(window, cx, |window, cx| window.press("down", cx));
    act(window, cx, |window, cx| {
        let field = SharedString::from("percent-field");
        window.within(field).click("decrement", cx);
    });
    assert_eq!(*emitted.borrow(), [Some(55), Some(50), Some(45), Some(40)]);

    act(window, cx, |window, cx| {
        field.update(cx, |field, cx| field.set_value(Some(97), window, cx));
        window.blur(cx);
    });
    act(window, cx, |window, cx| {
        window.click("percent", cx);
        window.press("up", cx);
        window.press("up", cx);
    });
    assert_eq!(emitted.borrow().last(), Some(&Some(99)));
    assert_eq!(emitted.borrow().len(), 5);
}

#[gpui_kit::test]
fn set_value_is_silent_and_waits_for_the_user_to_finish(cx: &mut TestAppContext) {
    let (window, field, emitted) = open(cx, |field| field);

    act(window, cx, |window, cx| {
        field.update(cx, |field, cx| field.set_value(Some(60), window, cx));
    });
    assert_eq!(text(window, cx), "60");
    assert!(emitted.borrow().is_empty());

    replace_text(window, cx, "7");
    act(window, cx, |window, cx| {
        field.update(cx, |field, cx| field.set_value(Some(80), window, cx));
    });
    assert_eq!(text(window, cx), "7");

    act(window, cx, Window::blur);
    assert_eq!(text(window, cx), "80");
    assert_eq!(*emitted.borrow(), [Some(10)]);
}

#[gpui_kit::test]
fn leaving_an_out_of_range_value_alone_keeps_it(cx: &mut TestAppContext) {
    let (window, field, emitted) = open(cx, |field| field);

    act(window, cx, |window, cx| {
        field.update(cx, |field, cx| field.set_value(Some(500), window, cx));
    });
    act(window, cx, |window, cx| window.click("percent", cx));
    act(window, cx, Window::blur);
    assert_eq!(text(window, cx), "500");
    assert!(emitted.borrow().is_empty());
}

#[gpui_kit::test]
fn a_disabled_field_ignores_input(cx: &mut TestAppContext) {
    let (window, field, emitted) = open(cx, |field| field);

    act(window, cx, |_, cx| {
        field.update(cx, |field, cx| field.set_disabled(true, cx));
    });
    act(window, cx, |window, cx| {
        window.click("percent", cx);
        window.input("7", cx);
        window
            .within(SharedString::from("percent-field"))
            .click("increment", cx);
    });
    assert_eq!(text(window, cx), "50");
    assert!(emitted.borrow().is_empty());
}

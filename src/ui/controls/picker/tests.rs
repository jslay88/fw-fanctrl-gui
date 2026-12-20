use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    div, point, prelude::*, px, AppContext, Context, Entity, IntoElement, Render, SharedString,
    TestAppContext, Window, WindowHandle,
};

use super::{Picked, Picker};
use crate::ui::testing::{self, act};

type Emitted = Rc<RefCell<Vec<SharedString>>>;

struct Host(Entity<Picker>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().items_start().child(self.0.clone())
    }
}

fn options(names: &[&'static str]) -> Vec<(SharedString, SharedString)> {
    names
        .iter()
        .map(|name| ((*name).into(), name.to_uppercase().into()))
        .collect()
}

/// Options a, b, and c with b selected.
fn open(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<Picker>, Emitted) {
    cx.update(gpui_kit::init);
    let mut picker = None;
    let (window, _) = testing::open(cx, |window, cx| {
        let entity = cx.new(|cx| {
            let mut picker = Picker::new("pick", "Pick", window, cx);
            picker.set_options(options(&["a", "b", "c"]), "b", window, cx);
            picker
        });
        picker = Some(entity.clone());
        cx.new(|_| Host(entity))
    });
    let picker = picker.expect("the window ran its builder");
    let emitted = Emitted::default();
    cx.update(|cx| {
        let emitted = Rc::clone(&emitted);
        cx.subscribe(&picker, move |_, event: &Picked, _| {
            emitted.borrow_mut().push(event.0.clone());
        })
        .detach();
    });
    (window, picker, emitted)
}

fn shown(window: WindowHandle<Root>, cx: &mut TestAppContext) -> String {
    act(window, cx, |window, _| {
        window.find("pick").value().unwrap_or_default().to_owned()
    })
}

fn is_open(window: WindowHandle<Root>, cx: &mut TestAppContext) -> bool {
    act(window, cx, |window, _| {
        window.find("pick").expanded() == Some(true) && window.try_find("pick-0").is_some()
    })
}

#[gpui_kit::test]
fn shows_the_selected_label_and_toggles_on_click(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx);
    assert_eq!(shown(window, cx), "B");
    assert!(!is_open(window, cx));

    act(window, cx, |window, cx| window.click("pick", cx));
    assert!(is_open(window, cx));
    act(window, cx, |window, _| {
        assert_eq!(window.find("pick-1").selected(), Some(true));
        assert_eq!(window.find("pick-2").label(), Some("C"));
        assert!(window.find("pick").bounds().size.width >= px(160.));
    });

    act(window, cx, |window, cx| window.click("pick", cx));
    assert!(!is_open(window, cx));
    assert!(emitted.borrow().is_empty());
}

#[gpui_kit::test]
fn picks_with_the_mouse(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx);
    act(window, cx, |window, cx| window.click("pick", cx));
    act(window, cx, |window, cx| window.click("pick-2", cx));
    assert_eq!(*emitted.borrow(), ["c"]);
    assert_eq!(shown(window, cx), "C");
    assert!(!is_open(window, cx));
}

#[gpui_kit::test]
fn navigates_and_picks_with_the_keyboard(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx);
    act(window, cx, |window, cx| window.press("tab", cx));
    act(window, cx, |window, cx| window.press("down", cx));
    assert!(is_open(window, cx));
    act(window, cx, |window, cx| {
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    });
    assert_eq!(*emitted.borrow(), ["c"]);
    assert!(!is_open(window, cx));

    act(window, cx, |window, cx| window.press("space", cx));
    act(window, cx, |window, cx| {
        window.press("up", cx);
        window.press("space", cx);
    });
    assert_eq!(*emitted.borrow(), ["c", "b"]);
}

#[gpui_kit::test]
fn dismissing_the_menu_changes_nothing(cx: &mut TestAppContext) {
    let (window, _, emitted) = open(cx);
    act(window, cx, |window, cx| window.click("pick", cx));
    act(window, cx, |window, cx| window.press("escape", cx));
    assert!(!is_open(window, cx));

    act(window, cx, |window, cx| window.click("pick", cx));
    let elsewhere = point(px(600.), px(600.));
    act(window, cx, |window, cx| {
        window.drag(elsewhere, elsewhere, cx);
    });
    assert!(!is_open(window, cx));
    assert_eq!(shown(window, cx), "B");
    assert!(emitted.borrow().is_empty());
}

#[gpui_kit::test]
fn updates_do_not_disturb_an_open_menu(cx: &mut TestAppContext) {
    let (window, picker, emitted) = open(cx);
    act(window, cx, |window, cx| window.click("pick", cx));
    act(window, cx, |window, cx| window.press("down", cx));

    act(window, cx, |window, cx| {
        picker.update(cx, |picker, cx| {
            picker.set_options(options(&["a", "b", "c"]), "b", window, cx);
            picker.set_options(options(&["new", "a", "b", "c"]), "a", window, cx);
        });
    });
    assert!(is_open(window, cx));
    assert_eq!(shown(window, cx), "A");

    // The highlight stayed on "c" although its position moved.
    act(window, cx, |window, cx| window.press("enter", cx));
    assert_eq!(*emitted.borrow(), ["c"]);
}

#[gpui_kit::test]
fn the_host_can_revert_a_choice(cx: &mut TestAppContext) {
    let (window, picker, emitted) = open(cx);
    act(window, cx, |window, cx| window.click("pick", cx));
    act(window, cx, |window, cx| window.click("pick-0", cx));
    assert_eq!(shown(window, cx), "A");

    act(window, cx, |window, cx| {
        picker.update(cx, |picker, cx| {
            picker.set_options(options(&["a", "b", "c"]), "b", window, cx);
        });
    });
    assert_eq!(shown(window, cx), "B");
    assert_eq!(*emitted.borrow(), ["a"]);
}

#[gpui_kit::test]
fn does_not_open_while_disabled(cx: &mut TestAppContext) {
    let (window, picker, _) = open(cx);
    act(window, cx, |_, cx| {
        picker.update(cx, |picker, cx| picker.set_disabled(true, cx));
    });
    act(window, cx, |window, cx| window.click("pick", cx));
    act(window, cx, |window, cx| {
        assert_eq!(window.find("pick").disabled(), Some(true));
        window.press("tab", cx);
        window.press("down", cx);
    });
    assert!(!is_open(window, cx));
}

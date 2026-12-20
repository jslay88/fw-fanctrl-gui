use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext, Entity, MouseDownEvent, MouseUpEvent, PlatformInput, SharedString,
    TestAppContext, Window, WindowHandle,
};

use super::{Sidebar, SidebarEvent, Strategies};
use crate::ui::testing::{self, act};

struct Fixture {
    window: WindowHandle<Root>,
    sidebar: Entity<Sidebar>,
    events: Rc<RefCell<Vec<SidebarEvent>>>,
}

/// `quiet` (default) and `medium`, with the latter selected.
fn strategies() -> Strategies {
    Strategies {
        names: vec!["quiet".into(), "medium".into()],
        selected: "medium".into(),
        default: "quiet".into(),
        ..Strategies::default()
    }
}

fn open(strategies: Strategies, cx: &mut TestAppContext) -> Fixture {
    cx.update(gpui_kit::init);
    let (window, sidebar) = testing::open(cx, |_, cx| {
        cx.new(|cx| {
            let mut sidebar = Sidebar::new(cx);
            sidebar.show(strategies, cx);
            sidebar
        })
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = Rc::clone(&events);
        cx.subscribe(&sidebar, move |_, event: &SidebarEvent, _| {
            events.borrow_mut().push(event.clone());
        })
        .detach();
    });
    Fixture {
        window,
        sidebar,
        events,
    }
}

impl Fixture {
    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.click(id, cx));
    }

    fn press(&self, key: &str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.press(key, cx));
    }

    fn input(&self, text: &str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.input(text, cx));
    }

    fn shows(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| window.try_find(id).is_some())
    }

    fn disabled(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| {
            window.find(id).disabled() == Some(true)
        })
    }

    fn take_events(&self) -> Vec<SidebarEvent> {
        self.events.take()
    }
}

fn renamed(to: &str) -> SidebarEvent {
    SidebarEvent::Rename {
        from: "medium".into(),
        to: to.to_owned(),
    }
}

#[gpui_kit::test]
fn lists_strategies_with_their_roles(cx: &mut TestAppContext) {
    let sidebar = open(
        Strategies {
            discharging: "medium".into(),
            charging: "medium".into(),
            ..strategies()
        },
        cx,
    );
    act(sidebar.window, cx, |window, _| {
        let quiet = window.find("strategy-quiet");
        assert_eq!(quiet.label(), Some("quiet, Default strategy"));
        assert_eq!(quiet.selected(), Some(false));
        let medium = window.find("strategy-medium");
        assert_eq!(
            medium.label(),
            Some("medium, Discharging strategy, Charging strategy")
        );
        assert_eq!(medium.selected(), Some(true));

        let quiet = SharedString::from("strategy-quiet");
        assert!(window.within(quiet.clone()).try_find("D").is_some());
        assert!(window.within(quiet).try_find("B").is_none());
        for badge in ["B", "C"] {
            let medium = SharedString::from("strategy-medium");
            assert!(window.within(medium).try_find(badge).is_some());
        }
    });
}

#[gpui_kit::test]
fn buttons_report_what_was_asked(cx: &mut TestAppContext) {
    let sidebar = open(
        Strategies {
            discharging: "quiet".into(),
            charging: "quiet".into(),
            ..strategies()
        },
        cx,
    );
    for (id, event) in [
        ("strategy-quiet", SidebarEvent::Select("quiet".into())),
        ("new-strategy", SidebarEvent::Add),
        ("duplicate-strategy", SidebarEvent::Duplicate),
        ("delete-strategy", SidebarEvent::Delete),
        ("set-default", SidebarEvent::SetDefault),
        ("set-battery", SidebarEvent::SetDischarging),
        ("clear-battery", SidebarEvent::ClearDischarging),
        ("set-charging", SidebarEvent::SetCharging),
        ("clear-charging", SidebarEvent::ClearCharging),
        ("import", SidebarEvent::Import),
        ("export-selected", SidebarEvent::ExportSelected),
        ("export-all", SidebarEvent::ExportAll),
    ] {
        sidebar.click(id, cx);
        assert_eq!(sidebar.take_events(), [event], "{id}");
    }
}

#[gpui_kit::test]
fn role_buttons_without_effect_are_disabled(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    for (id, disabled) in [
        ("set-default", false),
        ("set-battery", false),
        ("clear-battery", true),
        ("set-charging", false),
        ("clear-charging", true),
    ] {
        assert_eq!(sidebar.disabled(id, cx), disabled, "{id}");
    }

    let all_roles = Strategies {
        default: "medium".into(),
        discharging: "medium".into(),
        charging: "medium".into(),
        ..strategies()
    };
    act(sidebar.window, cx, |_, cx| {
        sidebar
            .sidebar
            .update(cx, |sidebar, cx| sidebar.show(all_roles, cx));
    });
    for (id, disabled) in [
        ("set-default", true),
        ("set-battery", true),
        ("clear-battery", false),
        ("set-charging", true),
        ("clear-charging", false),
    ] {
        assert_eq!(sidebar.disabled(id, cx), disabled, "{id}");
    }
}

#[gpui_kit::test]
fn enter_renames_once(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    sidebar.click("rename-strategy", cx);
    assert!(!sidebar.shows("strategy-medium", cx));
    // The old name is selected, so typing replaces it.
    sidebar.input(" balanced ", cx);
    sidebar.press("enter", cx);
    assert!(!sidebar.shows("rename-input", cx));
    assert_eq!(sidebar.take_events(), [renamed("balanced")]);
}

#[gpui_kit::test]
fn double_clicking_a_strategy_renames_it(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    act(sidebar.window, cx, |window, cx| {
        window.double_click("strategy-medium", cx);
    });
    assert!(sidebar.shows("rename-input", cx));
    assert_eq!(
        sidebar.take_events(),
        [SidebarEvent::Select("medium".into())]
    );
}

#[gpui_kit::test]
fn leaving_the_field_renames_once(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    sidebar.click("rename-strategy", cx);
    sidebar.input("balanced", cx);
    sidebar.click("strategy-quiet", cx);
    assert!(!sidebar.shows("rename-input", cx));
    assert_eq!(
        sidebar.take_events(),
        [renamed("balanced"), SidebarEvent::Select("quiet".into())]
    );

    sidebar.click("rename-strategy", cx);
    sidebar.input("even", cx);
    sidebar.press("tab", cx);
    assert!(!sidebar.shows("rename-input", cx));
    assert_eq!(sidebar.take_events(), [renamed("even")]);
}

#[gpui_kit::test]
fn escape_cancels_a_rename(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    sidebar.click("rename-strategy", cx);
    sidebar.input("balanced", cx);
    sidebar.press("escape", cx);
    assert!(!sidebar.shows("rename-input", cx));
    assert_eq!(sidebar.take_events(), []);
}

#[gpui_kit::test]
fn an_unchanged_or_blank_name_is_not_a_rename(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    for text in ["medium", "   "] {
        sidebar.click("rename-strategy", cx);
        sidebar.input(text, cx);
        sidebar.press("enter", cx);
        assert!(!sidebar.shows("rename-input", cx));
    }
    assert_eq!(sidebar.take_events(), []);
}

#[gpui_kit::test]
fn renaming_works_from_the_keyboard(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    sidebar.click("rename-strategy", cx);
    sidebar.press("escape", cx);
    // Focus is back on the button.
    sidebar.press("enter", cx);
    assert!(sidebar.shows("rename-input", cx));
    sidebar.input("balanced", cx);
    sidebar.press("enter", cx);
    assert!(!sidebar.shows("rename-input", cx));
    assert_eq!(sidebar.take_events(), [renamed("balanced")]);
}

#[gpui_kit::test]
fn a_rename_ends_when_its_strategy_disappears(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    sidebar.click("rename-strategy", cx);
    let without_medium = Strategies {
        names: vec!["quiet".into()],
        selected: "quiet".into(),
        ..strategies()
    };
    act(sidebar.window, cx, |_, cx| {
        sidebar
            .sidebar
            .update(cx, |sidebar, cx| sidebar.show(without_medium, cx));
    });
    assert!(!sidebar.shows("rename-input", cx));
    assert_eq!(sidebar.take_events(), []);
}

/// The second click of a double click at a place where `id` is by now.
fn second_click(window: &mut Window, id: &'static str, cx: &mut App) {
    let position = window.find(id).bounds().center();
    let down = MouseDownEvent {
        position,
        click_count: 2,
        ..MouseDownEvent::default()
    };
    let up = MouseUpEvent {
        position,
        click_count: 2,
        ..MouseUpEvent::default()
    };
    window.dispatch_event(PlatformInput::MouseDown(down), cx);
    window.dispatch_event(PlatformInput::MouseUp(up), cx);
}

#[gpui_kit::test]
fn a_double_click_across_two_strategies_does_not_rename(cx: &mut TestAppContext) {
    let sidebar = open(strategies(), cx);
    sidebar.click("strategy-medium", cx);
    act(sidebar.window, cx, |window, cx| {
        second_click(window, "strategy-quiet", cx);
    });
    assert!(!sidebar.shows("rename-input", cx));

    act(sidebar.window, cx, |window, cx| {
        second_click(window, "strategy-quiet", cx);
    });
    assert!(sidebar.shows("rename-input", cx));
}

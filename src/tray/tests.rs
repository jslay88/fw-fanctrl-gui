use std::sync::mpsc;

use ksni::Tray;

use super::*;
use crate::daemon::testing::{Running, Setup, NEVER, SOON};
use crate::models::fixtures;

fn tray(running: &Running, view: View) -> TrayIcon {
    TrayIcon {
        daemon: Arc::clone(&running.daemon),
        view,
        icon: decode_icon(include_bytes!("../../assets/icons/tray/tray-icon-64.png")),
    }
}

fn ready(edit: impl FnOnce(&mut crate::models::FanctrlState)) -> View {
    let mut snapshot = fixtures::snapshot();
    edit(snapshot.state.as_mut().unwrap());
    View::of(&snapshot)
}

/// The menu as text: `-` separators, `(o)`/`( )` radio items, `!` disabled.
fn describe(view: View) -> Vec<String> {
    let running = Setup::default().start();
    let mut lines = Vec::new();
    for item in tray(&running, view).menu() {
        match item {
            MenuItem::Separator => lines.push("-".to_owned()),
            MenuItem::Standard(item) => {
                let prefix = if item.enabled { "" } else { "!" };
                lines.push(format!("{prefix}{}", item.label));
            }
            MenuItem::RadioGroup(group) => {
                for (index, option) in group.options.iter().enumerate() {
                    assert!(option.enabled);
                    let mark = if index == group.selected { "o" } else { " " };
                    lines.push(format!("({mark}) {}", option.label));
                }
            }
            other => panic!("unexpected item {other:?}"),
        }
    }
    lines
}

fn click(tray: &mut TrayIcon, label: &str) {
    for item in tray.menu() {
        match item {
            MenuItem::Standard(item) if item.label == label => return (item.activate)(tray),
            MenuItem::RadioGroup(group) => {
                if let Some(index) = group.options.iter().position(|item| item.label == label) {
                    return (group.select)(tray, index);
                }
            }
            _ => {}
        }
    }
    panic!("no item labelled {label}");
}

#[test]
fn starts_with_only_open_and_quit() {
    assert_eq!(View::Starting.tooltip(), "Framework Fan Control");
    assert_eq!(
        describe(View::Starting),
        ["Open Framework Fan Control", "-", "Quit"]
    );
}

#[test]
fn marks_the_running_strategy() {
    let view = ready(|state| {
        state.strategy = "balanced".to_owned();
        state.is_default = false;
    });
    assert_eq!(view.tooltip(), "Framework Fan Control: balanced");
    assert_eq!(
        describe(view),
        [
            "Open Framework Fan Control",
            "-",
            "( ) quiet",
            "(o) balanced",
            "( ) agile",
            "-",
            "Reset to default",
            "Pause fan control",
            "-",
            "Quit"
        ]
    );
}

#[test]
fn offers_resume_and_marks_nothing_while_paused() {
    let view = ready(|state| state.active = false);
    assert_eq!(view.tooltip(), "Framework Fan Control: paused");
    assert_eq!(
        describe(view)[2..8],
        [
            "( ) quiet",
            "( ) balanced",
            "( ) agile",
            "-",
            "!Reset to default",
            "Resume fan control",
        ]
    );
}

#[test]
fn explains_why_the_service_is_unavailable() {
    let view = View::of(&fixtures::unavailable_snapshot());
    assert_eq!(
        describe(view),
        [
            "Open Framework Fan Control",
            "-",
            "!fw-fanctrl service unavailable",
            "-",
            "Quit"
        ]
    );
    for (probe, tooltip) in [
        (ProbeStatus::NotInstalled, "fw-fanctrl is not installed"),
        (ProbeStatus::Unsupported, "fw-fanctrl version unsupported"),
        (ProbeStatus::Ready, "fw-fanctrl service unavailable"),
    ] {
        assert_eq!(View::Unavailable(probe).tooltip(), tooltip);
    }
}

#[test]
fn telemetry_alone_does_not_change_the_view() {
    let view = ready(|_| {});
    let warmer = ready(|state| {
        state.temperature += 10.0;
        state.speed += 10.0;
    });
    assert_eq!(view, warmer);
    assert_ne!(view, ready(|state| state.active = false));
    assert_ne!(view, ready(|state| state.is_default = false));
    assert_ne!(
        view,
        ready(|state| {
            state.configuration.data.strategies.shift_remove("agile");
        })
    );
}

#[test]
fn underscores_in_names_are_not_access_keys() {
    let item = strategy_items(&["very_quiet".to_owned()], None);
    let MenuItem::RadioGroup(group) = item else {
        panic!("expected a radio group");
    };
    assert_eq!(group.options[0].label, "very__quiet");
}

#[test]
fn items_perform_their_action_in_order() {
    let mut setup = Setup::default();
    let (calls, called) = mpsc::channel();
    let strategies = calls.clone();
    setup.fanctrl.expect_set_strategy().returning(move |name| {
        strategies.send(format!("use {name}")).unwrap();
        Ok(())
    });
    let resets = calls.clone();
    setup.fanctrl.expect_reset_strategy().returning(move || {
        resets.send("reset".to_owned()).unwrap();
        Ok(())
    });
    let pauses = calls.clone();
    setup.fanctrl.expect_pause().returning(move || {
        pauses.send("pause".to_owned()).unwrap();
        Ok(())
    });
    setup.fanctrl.expect_resume().returning(move || {
        calls.send("resume".to_owned()).unwrap();
        Ok(())
    });
    let running = setup.start();

    let mut tray = tray(&running, ready(|_| {}));
    click(&mut tray, "agile");
    click(&mut tray, "quiet");
    click(&mut tray, "Reset to default");
    click(&mut tray, "Pause fan control");
    tray.view = ready(|state| state.active = false);
    click(&mut tray, "Resume fan control");

    for expected in ["use agile", "use quiet", "reset", "pause", "resume"] {
        assert_eq!(called.recv_timeout(SOON).unwrap(), expected);
    }
}

#[test]
fn open_and_quit_reach_the_daemon() {
    let running = Setup::default().start();
    let mut tray = tray(&running, View::Starting);

    click(&mut tray, "Open Framework Fan Control");
    running.launches.recv_timeout(SOON).unwrap();

    assert!(running.quit.recv_timeout(NEVER).is_err());
    click(&mut tray, "Quit");
    running.quit.recv_timeout(SOON).unwrap();
}

#[test]
fn icon_is_argb_in_network_byte_order() {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::GrayscaleAlpha);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[10, 255, 20, 128]).unwrap();
    writer.finish().unwrap();

    let icon = decode_icon(&png);
    assert_eq!((icon.width, icon.height), (2, 1));
    assert_eq!(icon.data, [255, 10, 10, 10, 128, 20, 20, 20]);
}

#[test]
fn embedded_icon_is_visible() {
    let running = Setup::default().start();
    let icons = tray(&running, View::Starting).icon_pixmap();
    assert_eq!((icons[0].width, icons[0].height), (64, 64));
    assert_eq!(icons[0].data.len(), 64 * 64 * 4);
    let (pixels, _) = icons[0].data.as_chunks::<4>();
    assert!(pixels.iter().any(|pixel| pixel[0] == 255));
}

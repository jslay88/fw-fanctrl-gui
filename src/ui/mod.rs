//! The window process: a GPUI client of the tray process.

mod app;
mod controls;
mod curve_chart;
mod gear;
mod model;
mod pages;
mod point_menu;
mod sidebar;
mod sparkline;
#[cfg(test)]
mod testing;
mod theme;
mod widgets;

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use futures::StreamExt;
use gpui_kit::{px, size, App, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions};

use crate::ipc::{self, ServerMessage};
use app::AppView;
use model::AppModel;

/// Matches the desktop file name so compositors show the right icon.
const APP_ID: &str = "fw-fanctrl-gui";
const TITLE: &str = "Framework Fan Control";

/// Runs the window until it is closed or the tray process goes away.
pub fn run() -> io::Result<()> {
    // Started through /proc/self/exe, so process lists would show "exe".
    let _ = std::fs::write("/proc/self/comm", APP_ID);
    // Without a display GPUI would carry on with an invisible window.
    if gpui_kit::guess_compositor() == "headless" {
        return Err(io::Error::other("no Wayland or X11 display to open on"));
    }
    let (backend, mut messages) = ipc::connect(&ipc::socket_path())?;

    let failure = Rc::new(RefCell::new(None));
    let report = Rc::clone(&failure);

    gpui_kit::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .with_assets(gear::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let backend = Rc::new(backend);
            cx.spawn(async move |cx| {
                // Opening only after the welcome means the first frame already
                // has data and the right theme.
                let Some(ServerMessage::Welcome(welcome)) = messages.next().await else {
                    cx.update(|cx| cx.quit());
                    return;
                };
                let opened = cx.update(|cx| {
                    let model = AppModel::new(Rc::clone(&backend) as _, *welcome, cx);
                    theme::apply(model.read(cx).settings().theme, None, cx);
                    let view_model = model.clone();
                    let window =
                        gpui_kit::open_window(window_options(cx), cx, move |window, cx| {
                            AppView::new(view_model, window, cx)
                        });
                    (model, window)
                });
                let (model, window) = opened;
                let (window, _view) = match window.await {
                    Ok(opened) => opened,
                    Err(error) => {
                        *report.borrow_mut() = Some(format!("{error:#}"));
                        cx.update(|cx| cx.quit());
                        return;
                    }
                };

                while let Some(message) = messages.next().await {
                    match message {
                        ServerMessage::Quit => break,
                        ServerMessage::Activate { .. } => {
                            let raised = window.update(cx, |_, window, _| window.activate_window());
                            if raised.is_ok() {
                                backend.confirm_activation();
                            }
                        }
                        ServerMessage::Telemetry(snapshot) => {
                            model.update(cx, |model, cx| model.record(*snapshot, cx));
                        }
                        ServerMessage::Welcome(_) | ServerMessage::Reply { .. } => {}
                    }
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        });

    match failure.take() {
        Some(error) => Err(io::Error::other(format!(
            "failed to open the window: {error}"
        ))),
        None => Ok(()),
    }
}

fn window_options(cx: &mut App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1200.), px(980.)),
            cx,
        ))),
        window_min_size: Some(size(px(800.), px(560.))),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..TitlebarOptions::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    }
}

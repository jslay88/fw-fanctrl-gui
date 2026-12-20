use std::os::unix::net::UnixStream;
use std::time::Instant;

use futures::executor::block_on;
use futures::StreamExt;

use super::*;
use crate::daemon::testing::{connect, Running, Setup, NEVER, SOON};
use crate::ipc::{self, ClientMessage};

fn wait_for_answer(running: &Running) {
    let deadline = Instant::now() + SOON;
    while running.daemon.window.lock().unwrap().unanswered.is_some() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[test]
fn opening_twice_raises_the_attached_window() {
    let running = Setup::default().start();
    running.daemon.open_window(Some("first".to_owned()));
    let window = running.launches.recv_timeout(SOON).unwrap();
    assert_eq!(window.activation_token.as_deref(), Some("first"));
    let (backend, mut messages, _) = connect(&running);

    running.daemon.open_window(Some("second".to_owned()));
    assert_eq!(
        block_on(messages.next()),
        Some(ServerMessage::Activate {
            activation_token: Some("second".to_owned())
        })
    );
    backend.confirm_activation();
    wait_for_answer(&running);

    drop(window);
    assert!(running.launches.recv_timeout(NEVER).is_err());
}

#[test]
fn a_starting_window_answers_open_requests_by_attaching() {
    let running = Setup::default().start();
    running.daemon.open_window(None);
    let window = running.launches.recv_timeout(SOON).unwrap();
    running.daemon.open_window(None);
    let _connection = connect(&running);

    wait_for_answer(&running);
    drop(window);
    assert!(running.launches.recv_timeout(NEVER).is_err());
}

#[test]
fn an_exiting_window_is_replaced_once_it_is_gone() {
    let running = Setup::default().start();
    running.daemon.open_window(None);
    let window = running.launches.recv_timeout(SOON).unwrap();
    let (_backend, mut messages, _) = connect(&running);

    // Still attached, but the window ignores the request because it is closing.
    running.daemon.open_window(Some("token".to_owned()));
    assert!(matches!(
        block_on(messages.next()),
        Some(ServerMessage::Activate { .. })
    ));
    assert!(running.launches.recv_timeout(NEVER).is_err());

    drop(window);
    let replacement = running.launches.recv_timeout(SOON).unwrap();
    assert_eq!(replacement.activation_token.as_deref(), Some("token"));
}

#[test]
fn a_closed_window_can_be_opened_again() {
    let running = Setup::default().start();
    running.daemon.open_window(None);
    drop(running.launches.recv_timeout(SOON).unwrap());
    // Covers both orders of the exit being noticed and the next request.
    running.daemon.open_window(None);
    running.launches.recv_timeout(SOON).unwrap();
}

#[test]
fn the_window_opens_on_the_display_of_the_latest_launch() {
    let running = Setup::default().start();
    running.daemon.open_window(None);
    let window = running.launches.recv_timeout(SOON).unwrap();
    assert_eq!(window.display, None, "the one of the tray process");
    drop(window);

    let vars = [("WAYLAND_DISPLAY".to_owned(), "wayland-1".to_owned())];
    let display = Display::from_vars(vars.into_iter());
    let (mut ours, theirs) = UnixStream::pair().unwrap();
    let open = ClientMessage::Open {
        activation_token: None,
        display: display.clone(),
    };
    ipc::send(&mut ours, &open).unwrap();
    drop(ours);
    running.daemon.serve(&theirs).unwrap();
    let window = running.launches.recv_timeout(SOON).unwrap();
    assert_eq!(window.display, Some(display));
}

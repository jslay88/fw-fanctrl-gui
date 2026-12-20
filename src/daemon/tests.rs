use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;

use futures::executor::block_on;
use futures::StreamExt;
use mockall::predicate::eq;

use super::testing::{connect, Setup, SOON};
use super::*;
use crate::fanctrl::FanctrlError;
use crate::ipc::{self, Backend, ClientMessage, SocketBackend};
use crate::models::{fixtures, FanctrlConfig, ServiceStatus};
use crate::systemd::UnitAction;

fn request(backend: &SocketBackend, request: Request) -> RequestResult {
    block_on(backend.request(request))
}

fn charging_with(strategy: &str) -> AppSettings {
    AppSettings {
        charging_strategy: strategy.to_owned(),
        ..AppSettings::default()
    }
}

#[test]
fn a_window_gets_current_state_and_then_every_sample() {
    let setup = Setup {
        settings: AppSettings {
            poll_interval_ms: 1234,
            ..AppSettings::default()
        },
        ..Setup::default()
    };
    let running = setup.start();
    running.daemon.tick();

    let (_backend, mut messages, welcome) = connect(&running);
    assert_eq!(welcome.settings.poll_interval_ms, 1234);
    assert_eq!(welcome.history.temperature, [55.0]);
    let snapshot = welcome.snapshot.unwrap();
    assert_eq!(snapshot.state, Some(fixtures::state()));

    running.daemon.tick();
    assert_eq!(
        block_on(messages.next()),
        Some(ServerMessage::Telemetry(Box::new(snapshot)))
    );
}

#[test]
fn requests_are_answered_with_their_outcome() {
    let mut setup = Setup::default();
    setup
        .fanctrl
        .expect_set_strategy()
        .with(eq("agile"))
        .returning(|_| Ok(()));
    setup
        .fanctrl
        .expect_pause()
        .returning(|| Err(FanctrlError::ServiceDown("socket".to_owned())));
    setup.systemd.expect_status().returning(|| {
        Ok(ServiceStatus {
            active_state: "active".to_owned(),
            enabled_state: "enabled".to_owned(),
        })
    });
    let running = setup.start();
    let (backend, _messages, _) = connect(&running);

    assert_eq!(
        request(&backend, Request::SetStrategy("agile".to_owned())),
        Ok(Reply::Done)
    );
    let refreshes = running.daemon.refreshes.lock().unwrap();
    assert!(refreshes.try_recv().is_ok(), "success refreshes telemetry");

    assert_eq!(
        request(&backend, Request::Pause),
        Err("fw-fanctrl service is not reachable: socket".to_owned())
    );
    assert!(refreshes.try_recv().is_err(), "nothing changed");

    let Ok(Reply::ServiceStatus(status)) = request(&backend, Request::ServiceStatus) else {
        panic!("expected a status");
    };
    assert_eq!(status.enabled_state, "enabled");
}

#[test]
fn a_waiting_service_action_does_not_hold_up_other_requests() {
    let mut setup = Setup::default();
    let (confirm, confirmed) = mpsc::channel::<()>();
    let confirmed = Mutex::new(confirmed);
    setup.systemd.expect_action().returning(move |_| {
        let _ = confirmed.lock().unwrap().recv();
        Ok(())
    });
    setup.fanctrl.expect_resume().returning(|| Ok(()));
    let running = setup.start();
    let (backend, _messages, _) = connect(&running);

    let action = backend.request(Request::ServiceAction(UnitAction::Restart));
    assert_eq!(request(&backend, Request::Resume), Ok(Reply::Done));
    drop(confirm);
    assert_eq!(block_on(action), Ok(Reply::Done));
}

#[test]
fn saved_charging_options_apply_at_startup() {
    let mut setup = Setup::default();
    let (calls, called) = mpsc::channel();
    setup.fanctrl.expect_set_strategy().returning(move |name| {
        calls.send(name.to_owned()).unwrap();
        Ok(())
    });
    setup.settings = charging_with("agile");
    let _running = setup.start();
    assert_eq!(called.recv_timeout(SOON).unwrap(), "agile");
}

#[test]
fn quick_settings_changes_apply_in_order() {
    let mut setup = Setup::default();
    let (calls, called) = mpsc::channel();
    setup.fanctrl.expect_set_strategy().returning(move |name| {
        calls.send(name.to_owned()).unwrap();
        Ok(())
    });
    let running = setup.start();
    let (backend, _messages, _) = connect(&running);

    let names: Vec<String> = (0..50).map(|i| format!("strategy-{i}")).collect();
    let replies: Vec<_> = names
        .iter()
        .map(|name| backend.request(Request::UpdateSettings(charging_with(name))))
        .collect();
    for reply in replies {
        assert_eq!(block_on(reply), Ok(Reply::Done));
    }

    assert_eq!(called.try_iter().collect::<Vec<_>>(), names);
    assert_eq!(running.daemon.settings().charging_strategy, "strategy-49");
    let store = SettingsStore::new(running.dir.path().join("settings.json"));
    assert_eq!(store.load(), running.daemon.settings());
}

#[test]
fn only_changed_settings_reach_the_core() {
    let mut setup = Setup::default();
    setup
        .fanctrl
        .expect_set_strategy()
        .times(1)
        .returning(|_| Ok(()));
    // The battery is at 70%, so the threshold ends charging early.
    setup
        .fanctrl
        .expect_reset_strategy()
        .times(1)
        .returning(|| Ok(()));
    let running = setup.start();
    let (backend, _messages, _) = connect(&running);

    let mut settings = charging_with("agile");
    for edit in [
        (|_| {}) as fn(&mut AppSettings),
        |settings| settings.poll_interval_ms = 5000,
        |settings| settings.start_minimized = true,
        |settings| settings.charged_threshold_percent = 60,
        |settings| settings.charged_threshold_enabled = true,
    ] {
        edit(&mut settings);
        assert_eq!(
            request(&backend, Request::UpdateSettings(settings.clone())),
            Ok(Reply::Done)
        );
    }
}

#[test]
fn settings_that_cannot_be_saved_still_apply() {
    let mut setup = Setup::default();
    setup
        .fanctrl
        .expect_set_strategy()
        .times(1)
        .returning(|_| Ok(()));
    let running = setup.start();
    let (backend, _messages, _) = connect(&running);
    let file = running.dir.path().join("settings.json");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir_all(file.join("in-the-way")).unwrap();

    let error = request(&backend, Request::UpdateSettings(charging_with("agile"))).unwrap_err();
    assert!(error.starts_with("failed to save settings: "), "{error}");
}

#[test]
fn closed_windows_are_forgotten() {
    let running = Setup::default().start();
    let (ours, theirs) = UnixStream::pair().unwrap();
    let daemon = Arc::clone(&running.daemon);
    let serving = std::thread::spawn(move || daemon.serve(&ours));
    let mut reader = BufReader::new(theirs.try_clone().unwrap());
    ipc::send(&mut &theirs, &ClientMessage::Attach).unwrap();
    reader.read_line(&mut String::new()).unwrap();
    assert_eq!(running.daemon.hub.lock().unwrap().windows.len(), 1);

    theirs.shutdown(std::net::Shutdown::Both).unwrap();
    serving.join().unwrap().unwrap();

    let deadline = std::time::Instant::now() + SOON;
    while !running.daemon.hub.lock().unwrap().windows.is_empty() {
        assert!(std::time::Instant::now() < deadline);
        running.daemon.tick();
    }
}

#[test]
fn unsaved_edits_are_passed_to_the_next_window() {
    let running = Setup::default().start();
    let draft = SavedDraft {
        config: FanctrlConfig {
            default_strategy: "agile".to_owned(),
            ..fixtures::config()
        },
        selected: "agile".to_owned(),
        baseline: fixtures::config(),
        renames: [("balanced".to_owned(), "even".to_owned())].into(),
    };
    let (first, _messages, welcome) = connect(&running);
    assert_eq!(welcome.draft, None);
    first.keep_draft(Some(draft.clone()));
    // Answered only after the draft was read.
    request(&first, Request::UpdateSettings(AppSettings::default())).unwrap();

    let (second, _messages, welcome) = connect(&running);
    assert_eq!(welcome.draft.as_deref(), Some(&draft));
    second.keep_draft(None);
    request(&second, Request::UpdateSettings(AppSettings::default())).unwrap();
    assert_eq!(connect(&running).2.draft, None);
}

#[test]
fn a_malformed_message_ends_the_connection() {
    let running = Setup::default().start();
    let (ours, theirs) = UnixStream::pair().unwrap();
    let daemon = Arc::clone(&running.daemon);
    let serving = std::thread::spawn(move || daemon.serve(&ours));
    ipc::send(&mut &theirs, &"nonsense").unwrap();
    assert!(serving.join().unwrap().is_err());
    let read = BufReader::new(theirs).read_line(&mut String::new());
    assert!(matches!(read, Ok(0) | Err(_)));
}

#[test]
fn a_hung_service_does_not_block_quitting() {
    let mut setup = Setup::default();
    let (_hang, hung) = mpsc::channel::<()>();
    let hung = Mutex::new(hung);
    setup.fanctrl = crate::fanctrl::MockFanctrlClient::new();
    setup.fanctrl.expect_state().returning(move || {
        let _ = hung.lock().unwrap().recv();
        Ok(fixtures::state())
    });
    let running = setup.start();
    let daemon = Arc::clone(&running.daemon);
    std::thread::spawn(move || daemon.poll());
    running.daemon.quit();
    running.quit.recv_timeout(SOON).unwrap();
}

#[test]
fn polling_samples_again_when_asked_to_refresh() {
    let mut setup = Setup {
        settings: AppSettings {
            poll_interval_ms: MAX_POLL_INTERVAL_MS,
            ..AppSettings::default()
        },
        ..Setup::default()
    };
    setup.fanctrl.expect_resume().returning(|| Ok(()));
    let running = setup.start();
    let (backend, mut messages, _) = connect(&running);
    let daemon = Arc::clone(&running.daemon);
    std::thread::spawn(move || daemon.poll());
    let is_sample = |message| matches!(message, Some(ServerMessage::Telemetry(_)));
    assert!(is_sample(block_on(messages.next())));

    let started = std::time::Instant::now();
    assert_eq!(request(&backend, Request::Resume), Ok(Reply::Done));
    assert!(is_sample(block_on(messages.next())));
    assert!(started.elapsed() < Duration::from_millis(MAX_POLL_INTERVAL_MS));
}

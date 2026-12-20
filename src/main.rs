use std::process::ExitCode;

use fw_fanctrl_gui::{daemon, ui};

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        None => daemon::run(),
        Some(daemon::WINDOW_ARG) => ui::run(),
        Some("--version" | "-V") => {
            println!("fw-fanctrl-gui {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(other) => {
            eprintln!("fw-fanctrl-gui: unknown argument '{other}'");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = result {
        eprintln!("fw-fanctrl-gui: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

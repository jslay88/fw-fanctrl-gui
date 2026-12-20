# AGENTS.md

Guidance for AI agents and contributors working in this repository.

## What this is

A native desktop app in Rust, built with [GPUI](https://www.gpui.rs/), that provides a GUI for
[fw-fanctrl](https://github.com/TamtamHero/fw-fanctrl): fan curve editing, live telemetry,
and a tray profile switcher for Framework laptops on Linux.

## Key architectural facts

- **Two processes, one binary.** The _tray process_ (`src/daemon/`, started with no
  arguments) is long-lived: it polls telemetry, owns settings and the tray icon, and applies
  the charging strategy. The _window process_ (`src/ui/`, started by the tray process with
  `--window`) exists only while the window is open.
- **The tray process must never touch the GPU.** Graphics drivers hold on to memory
  for as long as a process lives, so only the window process initializes GPUI, and
  closing the window exits that process. Keep GPUI out of everything outside `src/ui/`.
- The processes exchange newline-delimited JSON (`src/ipc/`) over
  `$XDG_RUNTIME_DIR/fw-fanctrl-gui/control.sock`. A second launch connects to that socket and
  asks the running tray process to open or raise the window. The window performs no fan or
  service operations itself; it sends a `Request`.
- **The app never elevates.** The fw-fanctrl service socket
  (`/run/fw-fanctrl/.fw-fanctrl.commands.sock`) is world-writable; the root service executes
  commands (including `set_config`, which writes `/etc/fw-fanctrl/config.json`) on behalf of
  any user. systemd unit operations use plain `systemctl`, which triggers a polkit dialog.
  Never add sudo/pkexec calls.
- The tray process shells out to `fw-fanctrl --output-format JSON <cmd>` and parses JSON. Set
  `FW_FANCTRL_BIN` to use a different executable.
- Fan RPM is read from sysfs (`/sys/class/hwmon/*/`, the `cros_ec` hwmon).
- Battery state is read from `/sys/class/power_supply/BAT*/status`. fw-fanctrl only
  distinguishes discharging; the app itself switches strategies on charge start/end
  (`AppCore::power_tick`, driven by the telemetry poller).

## Layout

- `src/core.rs` — `AppCore`, the operations behind every request. Its effect boundaries are
  traits (`FanctrlClient`, `SystemdClient`, `HwmonReader`, `PowerReader`) in `src/fanctrl/`,
  `src/systemd/`, `src/hwmon/`, and `src/power/`, each with a production implementation and a
  mockall mock.
- `src/daemon/`, `src/tray.rs`, `src/ipc/` — tray process, StatusNotifierItem, protocol.
- `src/curve.rs`, `src/config.rs`, `src/config_edit.rs`, `src/porting.rs`, `src/history.rs` —
  pure logic without I/O or GPUI.
- `src/ui/` — the window. `model.rs` holds the state shared by the pages in `pages/`;
  `theme.rs` and `widgets.rs` hold shared styling and controls.
- `assets/icons/` — app and tray icons. `packaging/` — desktop file, AppStream metadata, AUR
  and AppImage files.
- `.github/workflows/quality.yml` — reusable lint/test/coverage job shared by CI and release;
  `package.yml` does the same for building and checking the deb, rpm, and AppImage.

## Commands

```bash
make lint       # rustfmt check + cargo check + clippy (-D warnings)
make format     # rustfmt
make test       # cargo test
make coverage   # cargo llvm-cov with an 80% line gate
make dev        # run the app against a fake fan service
make run        # run the app against the real fan service
make build      # release binary
make bundle     # deb, rpm, and AppImage in target/bundle/
make setup      # enable the pre-commit hook
```

Use `make dev` when trying changes: it isolates the app from the real fan service, systemd,
and your settings (`scripts/dev-sandbox.sh` and `scripts/fake-fw-fanctrl.py`). `make run`
controls real fans and joins an already running copy of the app instead of starting a new
tray process.

After `make setup`, git commits run `make lint` through `.githooks/pre-commit`. Skip in a
pinch with `git commit --no-verify`.

The Rust version comes from `.tool-versions` (asdf), locally and in CI; GPUI needs 1.100 or
newer. System packages needed to build are listed in `.github/workflows/quality.yml` for
Ubuntu; on Arch they are
`base-devel fontconfig freetype2 libxcb libxkbcommon libxkbcommon-x11`.

## Conventions

- Files target <=300-400 lines; split by responsibility when exceeded.
- Minimal inline comments (only genuinely non-obvious logic). Public APIs get rustdoc
  `///` instead.
- Curve math and config mutations are pure functions (`src/curve.rs`, `src/config_edit.rs`)
  so they are trivially testable.
- Never spawn real processes in tests. Use mockall against the trait boundaries.
- UI tests use `#[gpui_kit::test]` with the scripted backend in `src/ui/testing.rs` and run
  headless. Interactive elements need a stable id and an accessibility label, plus
  `.test_support()` so tests can find them.
- Import `TestSupportExt` from `gpui_kit`, not `gpui_kit::test`: the latter exists only in
  test builds. `make lint` catches this with a build without dev-dependencies.
- Never block the UI thread; run async work with `cx.spawn` and update through weak entities.
- 80% coverage is enforced; write tests alongside features, not after. Only process glue is
  excluded (`main.rs`, `ui/mod.rs`, `systemd/systemctl.rs`).

## Release

Pushing a semantic tag (`vX.Y.Z`) triggers `.github/workflows/release.yml`: it re-runs
the quality workflow, verifies the tag matches `Cargo.toml`, builds deb/rpm/AppImage bundles
with `make bundle`, publishes a GitHub Release, and pushes an updated PKGBUILD to the AUR
(`fw-fanctrl-gui-bin`).

Use `make bump VERSION=<version>` to update `Cargo.toml` and `Cargo.lock`; then commit, tag
with `git tag -s`, and push the tag. AUR publishing requires the `AUR_USERNAME`, `AUR_EMAIL`,
and `AUR_SSH_PRIVATE_KEY` repository secrets.

## Gotchas

- Tag version must match `Cargo.toml` or the release workflow fails fast.
- `fw-fanctrl set_config` expects the _entire_ config JSON, not a patch.
- The service rejects deleting/renaming a strategy referenced by `defaultStrategy` or
  `strategyOnDischarging`; the UI guards this.
- GNOME needs the AppIndicator extension for the tray icon; this is a GNOME limitation,
  not a bug.
- The window's app id, the desktop file name, and `StartupWMClass` must all stay
  `fw-fanctrl-gui`, or compositors lose the window icon.
- The binary links only libxcb, libxkbcommon, and libxkbcommon-x11 beyond libc; Wayland, EGL,
  and Vulkan are loaded at run time, so packaging tools cannot detect them and they are
  listed by hand in `Cargo.toml`, `packaging/aur/`, and `packaging/appimage/bundle.yml`.
  Vulkan is optional: without its loader the app renders with OpenGL.
- The AppImage bundles no libraries (`scripts/build-appimage.sh`) and requires host
  `fw-fanctrl`; see `packaging/aur/PKGBUILD-appimage` for the Arch wrapper.
- Released packages are built on the oldest supported Ubuntu image, because the binary
  requires at least the glibc it was built with. The release workflow checks this.
- `src/daemon/legacy.rs` ends a still running 0.1.x (Tauri) on startup. Remove it once nobody
  upgrades from 0.1.x anymore.
- A file added to the packages must be added to the deb and rpm asset lists in `Cargo.toml`
  and to `make install`, which the AppImage and `fw-fanctrl-gui-git` use.

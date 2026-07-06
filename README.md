# fw-fanctrl-gui

[![CI](https://github.com/jslay88/fw-fanctrl-gui/actions/workflows/ci.yml/badge.svg)](https://github.com/jslay88/fw-fanctrl-gui/actions/workflows/ci.yml)
[![Release](https://github.com/jslay88/fw-fanctrl-gui/actions/workflows/release.yml/badge.svg)](https://github.com/jslay88/fw-fanctrl-gui/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

A graphical fan curve editor, live telemetry dashboard, and tray profile switcher for
[fw-fanctrl](https://github.com/TamtamHero/fw-fanctrl) on Framework laptops.

<!-- TODO: screenshot docs/screenshots/dashboard.png -->
<!-- TODO: screenshot docs/screenshots/curve-editor.png -->
<!-- TODO: screenshot docs/screenshots/tray.png -->

## Features

- Draggable fan curve editor with live temperature overlay
- Strategy management: create, duplicate, rename, delete, set default/discharging
- Live dashboard: temperature, fan speed percentage, and fan RPM
- Tray icon with quick profile switching and pause/resume
- systemd service control with native polkit prompts
- Follows the system light/dark theme
- Runs fully unprivileged (see [Architecture](#architecture))

## Installation

TODO: AUR (`fw-fanctrl-gui-bin`), GitHub release artifacts, building from source.

## Requirements

- [fw-fanctrl](https://github.com/TamtamHero/fw-fanctrl) >= 1.0.x installed and running
- GNOME users: the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) for the tray icon (KDE works out of the box)

## Architecture

The app never runs as root and never calls pkexec/sudo:

- Profile switching, pause/resume, and even saving fan curves go through the fw-fanctrl
  command socket; the root-owned service validates and writes its own config.
- systemd start/stop/enable/disable use `systemctl`, which triggers a native polkit
  authentication dialog in a desktop session.

## Development

```bash
# Runtimes are pinned via asdf (.tool-versions)
asdf install

npm install
npm run tauri dev   # run the app
npm run lint        # eslint + prettier + clippy + rustfmt
npm run test        # vitest + cargo test
npm run coverage    # both coverage gates (80%)
```

## Release

TODO: bump + tag flow.

## License

[MIT](LICENSE)

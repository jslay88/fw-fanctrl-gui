#!/usr/bin/env bash
# Run a debug build isolated from the real fan service and user settings.
#
# Uses a fake fw-fanctrl and systemctl, private XDG directories, and a private
# session bus (so no tray icon appears). State persists in SANDBOX_DIR when set;
# SANDBOX_SETTINGS takes a JSON settings object.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
cargo build --manifest-path "$root/Cargo.toml"

sandbox="${SANDBOX_DIR:-$(mktemp -d)}"

# Processes of this run, recognized by the variable they inherit.
sandbox_pids() {
  grep -lzsx "FW_FANCTRL_SANDBOX_RUN=$$" /proc/[0-9]*/environ | cut -d/ -f3 || true
}

# Desktop portals and other services started on the private bus outlive it.
cleanup() {
  local signal pids
  for signal in TERM TERM KILL; do
    pids="$(sandbox_pids)"
    [[ -n "$pids" ]] || break
    # shellcheck disable=SC2086
    kill -s "$signal" $pids 2>/dev/null || true
    for _ in {1..20}; do
      [[ -n "$(sandbox_pids)" ]] || break
      sleep 0.1
    done
  done
  [[ -n "${SANDBOX_DIR:-}" ]] || rm -rf "$sandbox"
}
trap cleanup EXIT

mkdir -p "$sandbox"/{run,data/dev.jslay.fw-fanctrl-gui,state,config,bin}
chmod 700 "$sandbox/run"

if [[ -n "${SANDBOX_SETTINGS:-}" ]]; then
  printf '{"settings": %s}' "$SANDBOX_SETTINGS" \
    >"$sandbox/data/dev.jslay.fw-fanctrl-gui/settings.json"
fi
cat >"$sandbox/bin/systemctl" <<'EOF'
#!/bin/sh
case "$1" in
  is-active) echo active ;;
  is-enabled) echo enabled ;;
  *) echo "sandbox: systemctl $* not run" >&2; exit 1 ;;
esac
EOF
chmod +x "$sandbox/bin/systemctl"

# Keep the compositor reachable once XDG_RUNTIME_DIR moves.
if [[ -n "${WAYLAND_DISPLAY:-}" && "$WAYLAND_DISPLAY" != /* ]]; then
  export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
fi
# The KDE portal keeps logging errors without PipeWire.
if [[ -S "${XDG_RUNTIME_DIR:-}/pipewire-0" ]]; then
  ln -sfn "$XDG_RUNTIME_DIR/pipewire-0" "$sandbox/run/pipewire-0"
fi
export XDG_RUNTIME_DIR="$sandbox/run" XDG_DATA_HOME="$sandbox/data"
export XDG_STATE_HOME="$sandbox/state" XDG_CONFIG_HOME="$sandbox/config"
export PATH="$sandbox/bin:$PATH"
export FW_FANCTRL_BIN="$root/scripts/fake-fw-fanctrl.py"
export FAKE_FANCTRL_STATE="$sandbox/fanctrl.json"

# The tray process keeps running after the window closes; Ctrl+C ends it.
FW_FANCTRL_SANDBOX_RUN=$$ dbus-run-session -- "$target/debug/fw-fanctrl-gui"

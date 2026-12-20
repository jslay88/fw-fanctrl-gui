#!/usr/bin/env bash
# Install the GitHub release .deb payload system-wide on Arch/CachyOS.
# Uses pkexec so you get the normal graphical auth prompt (password/fingerprint).
set -euo pipefail

version="${1:-}"
repo="jslay88/fw-fanctrl-gui"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

if [[ -z "$version" ]]; then
  version="$(curl -fsSL "https://api.github.com/repos/${repo}/releases/latest" | jq -r .tag_name | sed 's/^v//')"
fi

deb="$workdir/fw-fanctrl-gui.deb"
url="https://github.com/${repo}/releases/download/v${version}/fw-fanctrl-gui_${version}_amd64.deb"

echo "Downloading ${url}"
curl -fsSL -o "$deb" "$url"
# Releases up to 0.1.1 compress the payload with gzip, later ones with xz.
payload="$(ar t "$deb" | grep '^data\.tar\.')"
ar p "$deb" "$payload" >"$workdir/$payload"

echo "Requesting admin rights to install v${version} under /usr ..."
pkexec tar -xf "$workdir/$payload" -C /

echo "Installed fw-fanctrl-gui ${version} to /usr/bin/fw-fanctrl-gui"

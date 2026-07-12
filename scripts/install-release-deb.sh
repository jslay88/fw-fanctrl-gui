#!/usr/bin/env bash
# Install the GitHub release .deb payload system-wide on Arch/CachyOS.
# Uses pkexec so you get the normal graphical auth prompt (password/fingerprint).
set -euo pipefail

version="${1:-}"
repo="jslay88/fw-fanctrl-gui"
root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

if [[ -z "$version" ]]; then
  version="$(curl -fsSL "https://api.github.com/repos/${repo}/releases/latest" | jq -r .tag_name | sed 's/^v//')"
fi

deb="fw-fanctrl-gui_${version}_amd64.deb"
url="https://github.com/${repo}/releases/download/v${version}/${deb}"

echo "Downloading ${url}"
curl -fsSL -o "${workdir}/${deb}" "${url}"
ar x "${workdir}/${deb}" data.tar.gz
mv data.tar.gz "${workdir}/data.tar.gz"

echo "Requesting admin rights to install v${version} under /usr ..."
pkexec tar -xzf "${workdir}/data.tar.gz" -C /

echo "Installed fw-fanctrl-gui ${version} to /usr/bin/fw-fanctrl-gui"

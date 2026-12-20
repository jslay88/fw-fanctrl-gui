---
name: release
description: Cut a release of fw-fanctrl-gui. Use when the user asks to release, publish, tag a version, bump the version, or ship a new version of this project.
disable-model-invocation: true
---

# Releasing fw-fanctrl-gui

Releases are driven by signed semantic tags. Pushing `vX.Y.Z` triggers
`.github/workflows/release.yml`, which re-runs quality gates, verifies version
consistency, builds deb/rpm/AppImage bundles, publishes a GitHub Release, and pushes an
updated `fw-fanctrl-gui-bin` PKGBUILD to the AUR.

## Workflow

1. Ensure `main` is clean and green:

```bash
git status --short          # must be empty
make lint test
```

2. Bump the version (updates `Cargo.toml` and `Cargo.lock`):

```bash
make bump VERSION=<version> # e.g. 0.2.0 — no leading "v"
```

3. Commit, tag (signed — all commits and tags in this repo are GPG-signed), and push:

```bash
git add -A && git commit -m "Release v<version>"
git tag -s v<version> -m "v<version>"
git push origin main v<version>
```

4. Watch the release run: `gh run watch` or check the Actions tab. The `version-check`
   job fails fast if the tag does not match `Cargo.toml`.

## Requirements

- Semantic version only (`X.Y.Z`, optional pre-release suffix).
- Repo secrets `AUR_USERNAME`, `AUR_EMAIL`, `AUR_SSH_PRIVATE_KEY` must be set for the
  AUR publish job (the SSH key must be registered with the AUR account that owns
  `fw-fanctrl-gui-bin`).
- If only the AUR job fails, fix and re-run that job from the Actions UI; do not re-tag.

## Gotchas

- Never move or force-push an existing tag; cut a patch release instead.
- Build release packages in CI, not locally. `cargo deb` needs `dpkg-shlibdeps` to fill in
  the linked libraries, and the binary requires at least the glibc it was built with.
- The release asset names set in the `Makefile` are an interface: the AUR PKGBUILDs and
  `scripts/install-release-deb.sh` download them by name.
- `cargo deb` compresses the payload with xz, and `packaging/aur/PKGBUILD.template`
  extracts `data.tar.xz`. Change both together.
- `scripts/build-appimage.sh` packs the app without any libraries and downloads the
  continuous `appimagetool`, whose type2 runtime does not need `libfuse.so.2`. Host
  dependencies are listed in `packaging/appimage/bundle.yml`, embedded in the AppImage.
- The AUR PKGBUILD is generated from `packaging/aur/PKGBUILD.template` by substituting
  `@VERSION@`, `@SHA256@` (of the released .deb), and `@LICENSE_SHA256@`.
- `fw-fanctrl-gui-git` (`packaging/aur/PKGBUILD-git`) is NOT part of the release
  workflow. VCS packages self-version via `pkgver()`; it is published to the AUR
  manually, once, and only re-pushed when the build steps or dependencies change
  (regenerate `.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO` when doing so).
- `fw-fanctrl-gui-appimage` (`packaging/aur/PKGBUILD-appimage`) is also manual:
  substitute `@VERSION@`, `@SHA256@` (of the released AppImage), and
  `@LICENSE_SHA256@`, then publish to the AUR when a release AppImage is available.

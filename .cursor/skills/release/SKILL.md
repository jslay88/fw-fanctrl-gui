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
npm run lint && npm run test
```

2. Bump the version (updates `package.json`, `src-tauri/Cargo.toml`,
   `src-tauri/tauri.conf.json`, and both lockfiles):

```bash
npm run bump -- <version>   # e.g. 0.2.0 — no leading "v"
```

3. Commit, tag (signed — all commits and tags in this repo are GPG-signed), and push:

```bash
git add -A && git commit -m "Release v<version>"
git tag -s v<version> -m "v<version>"
git push origin main v<version>
```

4. Watch the release run: `gh run watch` or check the Actions tab. The `version-check`
   job fails fast if the tag does not match all three version files.

## Requirements

- Semantic version only (`X.Y.Z`, optional pre-release suffix).
- Repo secrets `AUR_USERNAME`, `AUR_EMAIL`, `AUR_SSH_PRIVATE_KEY` must be set for the
  AUR publish job (the SSH key must be registered with the AUR account that owns
  `fw-fanctrl-gui-bin`).
- If only the AUR job fails, fix and re-run that job from the Actions UI; do not re-tag.

## Gotchas

- Never move or force-push an existing tag; cut a patch release instead.
- The AppImage build requires `NO_STRIP=true` (already set in the workflow) because
  linuxdeploy's bundled strip cannot handle modern glibc `.relr.dyn` sections.
- After bundling, `scripts/patch-appimage.sh` strips bundled EGL/Wayland/GL libs from
  the AppImage so WebKitGTK uses the host GPU stack (avoids blank-window
  `EGL_BAD_PARAMETER` crashes on Arch/CachyOS and other rolling distros), embeds
  `packaging/appimage/bundle.yml` (external runtime deps), and repacks with the
  type2 `appimagetool` runtime so users do not need `libfuse.so.2`.
- The AUR PKGBUILD is generated from `packaging/aur/PKGBUILD.template` by substituting
  `@VERSION@`, `@SHA256@` (of the released .deb), and `@LICENSE_SHA256@`.
- `fw-fanctrl-gui-git` (`packaging/aur/PKGBUILD-git`) is NOT part of the release
  workflow. VCS packages self-version via `pkgver()`; it is published to the AUR
  manually, once, and only re-pushed when the build steps or dependencies change
  (regenerate `.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO` when doing so).
- `fw-fanctrl-gui-appimage` (`packaging/aur/PKGBUILD-appimage`) is also manual:
  substitute `@VERSION@`, `@SHA256@` (of the released AppImage), and
  `@LICENSE_SHA256@`, then publish to the AUR when a release AppImage is available.

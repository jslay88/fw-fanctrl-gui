# Targets used by contributors, CI, and the AUR packages.
name := fw-fanctrl-gui
metainfo := dev.jslay.$(name).metainfo.xml
version := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
target_dir := $(or $(CARGO_TARGET_DIR),target)
bundle_dir := $(target_dir)/bundle
PREFIX ?= /usr/local
# Glue around processes and the platform, which unit tests do not start.
uncovered := src/(main|ui/mod|systemd/systemctl)\.rs

.PHONY: help build run dev lint format test coverage bundle deb rpm appimage install bump setup

help:
	@echo "Targets: build run dev lint format test coverage bundle deb rpm appimage install bump setup"

build:
	cargo build --release --locked

run:
	cargo run

dev:
	scripts/dev-sandbox.sh

# The plain check builds without dev-dependencies, whose features would
# otherwise hide imports that only exist in tests.
lint:
	cargo fmt --check
	cargo check
	cargo clippy --all-targets -- -D warnings

format:
	cargo fmt

test:
	cargo test

coverage:
	cargo llvm-cov --fail-under-lines 80 --ignore-filename-regex '$(uncovered)'

bundle: deb rpm appimage

deb: build
	mkdir -p $(bundle_dir)
	cargo deb --no-build --output $(bundle_dir)/$(name)_$(version)_amd64.deb

rpm: build
	mkdir -p $(bundle_dir)
	cargo generate-rpm --set-metadata 'version = "$(subst -,~,$(version))"' --output $(bundle_dir)/$(name)-$(version)-1.x86_64.rpm

appimage: build
	mkdir -p $(bundle_dir)
	scripts/build-appimage.sh $(bundle_dir)/$(name)_$(version)_amd64.AppImage

# Copies an existing release build, so `sudo make install` never compiles as root.
install:
	install -Dm755 $(target_dir)/release/$(name) $(DESTDIR)$(PREFIX)/bin/$(name)
	install -Dm644 packaging/$(name).desktop $(DESTDIR)$(PREFIX)/share/applications/$(name).desktop
	install -Dm644 packaging/$(metainfo) $(DESTDIR)$(PREFIX)/share/metainfo/$(metainfo)
	install -Dm644 assets/icons/32x32.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/32x32/apps/$(name).png
	install -Dm644 assets/icons/64x64.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/64x64/apps/$(name).png
	install -Dm644 assets/icons/128x128.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/128x128/apps/$(name).png
	install -Dm644 assets/icons/128x128@2x.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/256x256/apps/$(name).png

bump:
	scripts/bump-version.sh $(VERSION)

setup:
	git config core.hooksPath .githooks

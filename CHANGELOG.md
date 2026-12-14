# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- The desktop shell is now native **GPUI** (Rust, GPU-accelerated) instead of
  Tauri 2 + React/WebView2: the React frontend, the WebView shell and its IPC
  layer are gone, and the UI lives in `crates/app/src/ui`. No Node.js,
  WebView2 runtime or frontend build step is needed any more.

### Added

- Phase 4 updater: signed GitHub Releases checks, channel filtering, hash and
  Ed25519 signature verification that fails closed, release packaging scripts
  and a tagged-release CI workflow.
- Phase 2 maintenance: reversible cleaner with quarantine/restore, startup app
  toggles, local audit log with hashed paths, and the matching UI pages.
- Phase 3 customization: conservative per-user registry tweak catalog with
  exact-change preview, backups, Undo, and an audit trail.
- Phase 0 foundation: Tauri 2 + React/Vite/Tailwind workspace, IPC handshake
  (`app_ready`), persisted settings, six accent themes, collapsible sidebar,
  boot loader, rotating file logging, and CI (frontend, Rust, docs).
- Documentation set: architecture, development, user guide, permissions,
  threat model, updating; Apache-2.0 license and third-party notices.

## [0.1.0] - 2026-12-14

- Initial repository setup.

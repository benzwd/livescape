# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-01

### Changed

- The GUI accent color is now orange, and the sidebar shows the Livescape
  logo; the application icon was recolored to match.

### Fixed

- Importing a wallpaper that is already in the personal library no longer
  creates a duplicate copy.
- The GUI window now has a title and the `livescape` app ID, so
  compositors and taskbars can identify it.

## [0.1.0] - 2026-12-01

First public release.

### Added

- Wayland wallpaper daemon based on `wlr-layer-shell`, with per-output
  surfaces and monitor hotplug support.
- Video playback through FFmpeg and still images (PNG, JPEG), with `fill`,
  `fit`, `stretch` and `center` scaling modes.
- `shm` (CPU) and `egl` (OpenGL ES) rendering backends, with NV12 textures
  and GLSL shaders.
- Optional NVIDIA CUDA hardware decoding, including direct CUDA → OpenGL
  frame transfers.
- GPU crossfade transitions with configurable duration and easing.
- Unix socket IPC and the `ping`, `status`, `set` and `stop` commands, with
  asynchronous wallpaper loading.
- Persistent configuration (`config.toml`) and per-output wallpaper
  assignments (`state.toml`).
- Wallpaper library with thumbnails and a graphical gallery (`gui` feature).
- Arch Linux packaging: PKGBUILD, systemd user service, desktop entry and icon.

### Known issues

- A video wallpaper is not always restored after a display is reconnected.
- The GUI's Displays and Settings pages are not implemented yet.

[Unreleased]: https://github.com/benzwd/livescape/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/benzwd/livescape/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/benzwd/livescape/releases/tag/v0.1.0

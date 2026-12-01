# Livescape

Animated wallpaper engine for Wayland compositors that implement
`wlr-layer-shell` (Hyprland, Sway, river, …). It plays videos and still
images as wallpapers, per output, with GPU rendering and crossfade
transitions, and is driven by a small daemon and CLI.

> **Status: 0.1.0, first public release.** It works day to day, but the
> configuration format and IPC protocol may still change. See
> [TODO.md](TODO.md) for known limitations.

## Features

- Videos (FFmpeg) and images (PNG, JPEG) as wallpapers
- One wallpaper per output, or the same one on every output
- Rendering backends: `shm` (CPU) and `egl` (OpenGL ES)
- Optional NVIDIA hardware decoding (CUDA), with direct CUDA → OpenGL
  frame transfers
- GPU crossfade transitions with configurable duration and easing
- Monitor hotplug support, and wallpapers restored on restart
- Unix socket IPC: `ping`, `status`, `set`, `stop`
- Optional graphical wallpaper gallery (`gui` feature)

## Requirements

- A Wayland compositor that implements `zwlr_layer_shell_v1`
- FFmpeg, libEGL/libGLESv2 (libglvnd), Wayland client libraries
- For the GUI: Vulkan, fontconfig, freetype2, libxkbcommon
- For CUDA: the NVIDIA driver (`libcuda.so` is loaded at runtime)

Build requirements: a recent stable Rust toolchain, `clang` and
`pkg-config` (needed to generate the FFmpeg bindings).

## Installation

### Arch Linux

```sh
cd packaging/arch
makepkg -si
systemctl --user enable --now livescape.service
```

The service is tied to `graphical-session.target`. If your compositor does
not activate that target (for example Hyprland without uwsm), start the
daemon from your compositor configuration instead:

```ini
# hyprland.conf
exec-once = livescape daemon
```

### From source

```sh
cargo build --release --features gui   # drop --features gui for the CLI only
install -Dm755 target/release/livescape ~/.local/bin/livescape
```

## Usage

```sh
livescape daemon                          # start the daemon
livescape daemon --video ~/Videos/bg.mp4  # start with a given wallpaper
livescape set ~/Pictures/wall.png         # change the wallpaper on every output
livescape set ~/Videos/bg.mp4 --output DP-1
livescape status                          # outputs and current wallpapers
livescape ping
livescape stop
livescape gui                             # gallery (gui feature)
```

Run `livescape daemon --help` for every option. Options given on the
command line override the configuration file.

## Configuration

`$XDG_CONFIG_HOME/livescape/config.toml` (usually
`~/.config/livescape/config.toml`). Every key is optional; the defaults are:

```toml
[daemon]
fps = 60                  # 1–240
backend = "shm"           # "shm" | "egl"
hwdec = "none"            # "none" | "auto" | "cuda"
gpu_transfer = "download" # "download" | "direct" (CUDA → OpenGL, needs egl + cuda)

[transition]
duration = 800            # milliseconds, 0–10000
easing = "smooth-step"    # "linear" | "smooth-step" | "ease-in-out-cubic"

[wallpaper]
mode = "fill"             # "fill" | "fit" | "stretch" | "center"
loop = true
```

For GPU rendering and transitions, use `backend = "egl"`. On NVIDIA, add
`hwdec = "cuda"` and `gpu_transfer = "direct"`.

Other locations:

| Data                         | Path                                  |
| ---------------------------- | ------------------------------------- |
| Wallpaper assignments        | `$XDG_STATE_HOME/livescape/state.toml` |
| Imported wallpapers          | `$XDG_DATA_HOME/livescape/wallpapers`  |
| Thumbnails                   | `$XDG_CACHE_HOME/livescape/thumbnails` |
| Control socket               | `$XDG_RUNTIME_DIR/livescape/control.sock` |

## Development

```sh
cargo test --features gui
cargo run -- debug --help   # EGL, shader, NV12 and CUDA diagnostics
```

`vendor/xattr` is a patched copy of the `xattr` crate, applied through
`[patch.crates-io]`; review it whenever dependencies are updated.

## License

[MIT](LICENSE)

## CUDA / OpenGL interoperability

- [ ] Support CUDA context changes during playback.
- [ ] Replace global CUDA synchronization with finer-grained synchronization.
- [ ] Harden resource cleanup on CUDA errors.
- [ ] Support additional hardware pixel formats (P010).
- [ ] Support non-NVIDIA hardware acceleration.
- [ ] Investigate true zero-copy GPU interoperability.
- [ ] Avoid redundant EGL context surface switches.

## IPC and asynchronous source loading

- [ ] Cooperative cancellation of obsolete source loading
- [ ] Avoid blocking decoder joins on the rendering thread
- [ ] Move initial image scaling outside the rendering thread
- [ ] Handle unexpected source loader termination
- [ ] Add IPC protocol versioning
- [ ] Handle stale Unix socket after abnormal termination
- [ ] Add automated latest-request-wins regression tests
- [ ] Support request completion notifications

## Wallpaper transitions

- [ ] Preserve the current composited frame when interrupting a transition.
- [ ] Allocate transition framebuffers before activating a new transition.
- [ ] Recover gracefully from GPU rendering errors during transitions.
- [ ] Avoid blocking the event loop when destroying old video decoders.
- [ ] Handle transition completion independently of Wayland frame callbacks.
- [ ] Add linear-light color interpolation.
- [ ] Expose transition progress through IPC.
- [ ] Support runtime transition configuration.
- [ ] Add transitions for the SHM backend.
- [ ] Add automated GPU transition and resource lifecycle tests.
- [ ] Benchmark GPU usage and memory consumption during transitions.

## Persistence and configuration

- [ ] Automatically recover stale IPC sockets safely.
- [ ] Expose persistence errors through IPC status.
- [ ] Retry failed state saves.
- [ ] Refine explicit CLI media priority during hotplug.
- [ ] Handle repeated hotplug events during source loading.
- [ ] Add automated integration tests for the daemon request loop.

## GUI

- [ ] Implement Displays page.
- [ ] Implement Settings page.
- [ ] Implement remote wallpaper catalog.
- [ ] Add animated wallpaper previews.
- [ ] Improve gallery layout and visual polish.
- [ ] Improve request tracking across daemon restarts.
- [ ] Handle concurrent IPC requests more reliably.
- [ ] Add a timeout for wallpaper request tracking.
- [ ] Require explicit target selection after display removal.
- [ ] Review vendored xattr patch when dependencies are updated.


## Known bugs

- [ ] Fix wallpaper restoration after display reconnection.
  - Previously assigned video is not restored after hotplug.
  - Check persistent assignments and source reuse.
  - Add regression test.

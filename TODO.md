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

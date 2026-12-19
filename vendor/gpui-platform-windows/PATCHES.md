# gpui_platform_windows 0.3.0 (patched)

This is `gpui_platform_windows` 0.3.0 from crates.io with demand-driven frame
scheduling for the Windows platform backend used by GPUI Kit's `gpui-pre`
feature.

## Why

The stock Windows backend runs a `VSyncProvider` thread that calls
`DwmFlush()` at every compositor refresh and unconditionally invalidates every
window with `RedrawWindow(... RDW_INVALIDATE)` even when no view requested a
frame. Idle windows therefore keep both the worker thread and the UI thread
busy processing paints and frame requests at ~60 Hz.

## Patch

- Add a shared `FrameWake` condition variable that parks the VSync worker while
  no window has frame demand.
- Implement `PlatformWindow::frame_waker` / `schedule_frame` on `WindowsWindow`
  so `WindowInvalidator::set_dirty()` and GPUI's frame-demand paths wake the
  worker exactly when a frame is needed.
- The worker still waits for vsync, monitors device loss, reports
  presentability changes, and redraws presentable windows, but only after a
  real frame request. Hidden, minimized, or cloaked windows are skipped without
  latching a frame signal.
- Stop paths wake the worker so teardown does not wait for another refresh.
- Apply the requested initial window placement immediately with `SW_HIDE` when a
  window is created hidden, so offscreen/lazy windows render at the requested
  bounds before first show.

Upstream: https://github.com/zed-industries/zed (gpui snapshot 0.3.0).

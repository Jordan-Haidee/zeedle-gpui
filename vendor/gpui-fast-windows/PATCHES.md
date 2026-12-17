# gpui-fast-windows 0.1.23 (patched)

This is `gpui-fast-windows` 0.1.23 from crates.io with the upstream fix for
[since 0.1.23, a Windows window that stops drawing once it becomes
presentable](https://github.com/longbridge/gpui-fast/pull/268) applied
(commit `6b5c9c0518f538cc9694e17607761141287e37fb`:
`windows: Avoid lost VSync wakeup when a window is not presentable`).

## Why

In 0.1.23 the VSync worker leaves a pending `FrameRequest` untouched while a
window is hidden, minimized or DWM-cloaked. When the window becomes presentable
again, later `notify()` / `refresh()` calls coalesce into that stale pending
request and never wake the worker, so the window stops redrawing: hover
backgrounds never appear and clicks/keyboard change state without the screen
updating.

The patch moves a skipped request to a `DEFERRED` state, re-arms the worker
when visibility is restored (`WM_SHOWWINDOW` / minimize-restore / input), and
keeps a bounded retry for DWM-cloaked windows (which get no message on uncloak).

Revert by deleting the `[patch.crates-io] gpui-fast-windows` entry in
`Cargo.toml` once a gpui-fast release includes the fix.

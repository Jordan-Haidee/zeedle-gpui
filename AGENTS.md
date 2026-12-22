# Repository Guidelines

## Product and UI Fidelity

This repository recreates the desktop UI/UX of the sibling reference project `../zeedle-nsh` in GPUI Kit. Before changing a screen, inspect the corresponding code in `ui/AppView.tsx`, `ui/components/`, `theme.json`, `DESIGN.md`, and relevant app tests. Treat the reference as the source of truth for task flow, hierarchy, compact desktop density, window chrome, component shapes, interaction states, shortcuts, pointer behavior, and motion. If a referenced capability has no backend in this Rust application yet, keep its state and feedback honest; never imply that audio, file, or system operations succeeded when they did not.

For any UI work, read both `.agents/skills/gpui-kit/SKILL.md` and `.agents/skills/gpui-kit-design-guides/SKILL.md`, then read their normative coding and design guides. Verify component APIs against the locked `gpui-kit` version before using them; do not infer APIs from web frameworks or newer GPUI releases. Prefer standard semantic components, GPUI theme tokens, rem-based sizing, stable domain-derived IDs, and owner-controlled state. Preserve the reference's immediate content changes and restrained motion. The reference's authored motion is limited: sidebar width/content changes use a short ease-out transition, while song/lyric changes and seek-driven selection update immediately. Keep keyboard access, visible focus, and focus handoff when porting pointer interactions.

Reference appearance: Microsoft YaHei UI, a 900×510 default window with 850×500 minimum, a 40px hidden-titlebar row, 200px expanded / 54px collapsed navigation, pale panel surrounding a white/light or near-black dark content surface, muted blue accent, compact 10px content corner treatment, and a low-profile bottom player. The exact light/dark palettes and semantic roles are in `../zeedle-nsh/theme.json` (notably light accent `#005FB8`, dark accent `#6CC4FF`, dark background `#141414`). Use these values to map meaning onto the GPUI theme; do not scatter raw colors or fixed pixel dimensions through view code. Respect the guide's semantic-token and rem-scale rules, with explicit documented exceptions only where matching native window geometry requires physical units.

Reference navigation: Gallery, Search, Lyrics, Settings, About; F1–F5 select those pages. Space toggles play/pause; Left/Right seek 15 seconds (or move to the adjacent lyric while on Lyrics); Up/Down select previous/next. Playback shortcuts are suppressed while a text input is being edited. Double-click player metadata/time opens Lyrics; double-click Lyrics returns to Gallery. Song rows play on double-click and show a quiet hover wash; context menu and long press expose row actions. Lyrics are clickable to seek; the active line follows playback unless the user has recently scrolled manually. Maintain these as coherent keyboard and pointer contracts, including search focus handoff on navigation and blank-content press.

Reference surfaces: Gallery is a compact, sortable three-column song list above the persistent player. Search has a single underlined search field, a result count, and the same song-row language. Lyrics pairs album art/track metadata with a centered, scrollable lyric list; the active line is larger and accent-colored. Settings groups playback, window, and appearance options in quiet bordered cards. About is a centered identity/version view. The player has a thin seek track, artwork and track identity, repeat/previous/play-next/shuffle controls, elapsed/total time, and hover-revealed vertical volume adjustment. Spectrum visualization is an optional, low-opacity band of 48 live bars along the bottom edge; it is playback-reactive, not ambient decoration. Keep the feature hierarchy and compact proportions consistent across window resizing and both appearances.

The reference also includes local library scanning, playback, metadata editing, tray behavior, and persisted settings. Preserve those workflows when implementing their application support; until a capability is connected, use clearly non-committal sample state and honest status rather than fake success. Keep view state and backend operations separated so the UI can adopt real services without changing its interaction contract.

## Project Structure & Module Organization

This is a small Rust 2024 desktop application built on `gpui-kit`. Application code currently lives in `src/main.rs`; place additional Rust modules under `src/` and keep UI assets alongside the feature that uses them. `Cargo.toml` and `Cargo.lock` define and lock dependencies. `.cargo/config.toml` and `rust-toolchain.toml` configure the pinned nightly build. Generated output belongs in `target/` and is ignored by Git.

## Build, Test, and Development Commands

Use the pinned toolchain, which rustup selects automatically in this directory:

- `cargo run` builds and launches the application.
- `cargo build` compiles the development profile (Cranelift backend).
- `cargo check` checks Rust code without linking an executable.
- `cargo test` runs unit and integration tests.
- `cargo fmt --check` checks formatting; run `cargo fmt` to apply it.
- `cargo clippy --all-targets -- -D warnings` runs lint checks and treats warnings as errors.

The project enables eight rustc frontend jobs and disables incremental compilation to limit generated cache size. Avoid changing the pinned nightly or build settings without checking Cranelift component compatibility.

## Coding Style & Naming Conventions

Follow standard Rust formatting (`rustfmt`, four-space indentation). Use `snake_case` for modules, functions, and variables; `UpperCamelCase` for types and traits; and `SCREAMING_SNAKE_CASE` for constants. Keep UI behavior close to its owning view or module, and prefer clear, focused functions over large `main` implementations.

## Testing Guidelines

There are no tests in the repository yet. Add focused unit tests beside the code they cover with `#[cfg(test)]`; use `tests/` for integration tests. Run `cargo test` before submitting changes, and include regression coverage when fixing a bug.

## Commit & Pull Request Guidelines

The repository has no commit history yet, so no established commit convention can be inferred. Use concise imperative subjects, such as `Add settings window` or `Fix startup state`. Pull requests should explain the user-visible change, list validation commands and results, link related issues when applicable, and include screenshots for UI changes.

## Agent Working Rules

- Never run brute-force filesystem searches such as `find / -maxdepth N`. Locate things with targeted methods instead: known paths, `ls` of the relevant directory, `rg --files`/`rg -g` scoped to a project or home directory, `git ls-files`, or registry/tool caches under the relevant `CARGO_HOME`.

## Configuration & Generated Files

Keep `Cargo.lock` committed for reproducible application builds. Do not commit `target/` output or credentials; keep machine-specific secrets outside the repository.

## UI Review and Validation

For visible changes, compare the result with the relevant reference screen in both light and dark themes, at the default size and minimum supported size. Inspect real rendered windows and interaction states; code inspection or a single idle screenshot is not sufficient for visual work. Check keyboard focus, text editing, empty/loading/error states, pointer hover/press, resizing, and the relevant shortcut path. Use the GPUI Kit driver/offscreen facilities described by the skill when available; do not substitute a shared-desktop capture. Record any platform or offscreen-rendering limitation instead of claiming an unverified visual match. Before completion, run the Design Guides accessibility and design review checklists and the applicable Rust formatting/build checks.

# Zeedle GPUI fidelity implementation plan

**Goal:** Recreate the sibling application's desktop UI and interaction contracts in GPUI Kit.

**Architecture:** A window shell owns navigation and focus, while library, playback, lyrics, and settings state remain separate from their views. Integrations must report unavailable operations honestly until real services exist.

**Tech stack:** Rust 2024, locked gpui-kit 0.12, pinned nightly.

**Spec:** `AGENTS.md`, `../zeedle-nsh/DESIGN.md`, `../zeedle-nsh/theme.json`, and the corresponding reference UI and tests.

## Work sequence

- [ ] Establish theme tokens, window geometry, shell, navigation, and keyboard focus; compare both themes at default and minimum sizes.
- [ ] Implement gallery and search, sorting, filtering, row hover and actions, and input focus handoff; cover empty and populated states.
- [ ] Implement persistent player and lyrics, immediate seek/selection updates, keyboard and double-click interactions, and manual-scroll behavior.
- [ ] Implement settings and about with truthful backend capability state, then connect supported library and playback services without simulated success.
- [ ] Reproduce sidebar transition and playback-reactive spectrum only when real playback data is available.
- [ ] Run accessibility and design checklists, real-window interaction review, formatting, build, tests, and clippy. Record platform limitations.

## Review focus

Input focus must suppress playback shortcuts; filtering must preserve song identity; empty libraries must not imply playback; minimum window geometry must remain usable; theme changes and interrupted sidebar transitions must not leave stale state.

# Kravn desktop app: guide for agents

Rust with Tauri. The window is Leptos compiled to WebAssembly. The rules in
`../kravn-code/AGENTS.md` (limits, languages, shared files, testing with care) apply here
too. Read `docs/design.md` before changing how it connects to the agent.

## Structure

- `src-tauri/src/`: the native side. The first line of each file says what it is for.
- `ui/src/`: the window. `state.rs` has what can be tested without a browser.
- `ui/web/`: the page, its styles and the bridge to the shared panel.
- `test/`: full tests with a simulated Claude.

## Rules

- The chat is not changed here: it belongs to `../kravn-core`.
- Closing the window never stops work. Only "Turn off Kravn" does, and it asks first if
  something is running.
- Never run the app or its tests with the user's `HOME`: it changes the Mac's startup and
  the browser's configuration.
- UI texts go in `../kravn-core/locales`, in the thirteen languages.

## Commands

- Tests: `cargo test --target-dir /tmp/kravn-ui-test`, `test/app.py` and `test/editor.py`
- Build: `scripts/build.sh`, after the ones in `../kravn-core` and `../kravn-extension`

# Kravn

The desktop app, and the base of the Kravn platform. It keeps the agent running, so work
goes on with the window closed, and shows every conversation in one place: those started
here, in VS Code or in Chrome.

For now only for Macs with Apple Silicon.

## What it does

- **Chat and Code, apart.** Chat is for asking anything: it needs no folder, and can't use
  the terminal or touch files. Code is for working on a project. Cmd+1 and Cmd+2 switch.
- **Projects in Chat.** They group the conversations on one topic, with their own
  instructions and files, for any model. Deleting one keeps its conversations.
- **Search** (Cmd+K) in every conversation, by title and by what was said.
- **Pin, rename, archive, move or delete** a conversation from its `···` menu. Back and
  forward (Cmd+[ and Cmd+]) go through what you visited, and Cmd+B hides the list.
- **Every conversation on the left.** A dot shows which one is working, which one
  needs you and which one finished.
- **The same chat as in the editor,** with the same models, permissions and memory.
- **Changes on the right,** before and after allowing them.
- **Always on.** Closing the window, or Cmd+Q, leaves Kravn in the menu bar. It starts with
  the Mac; turn it off in Settings. "Turn off Kravn" stops everything.
- **Notifies** when something finishes or needs your permission.

## Build

You need Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen`, `tauri-cli` and
Python 3.

```sh
../kravn-core/scripts/build.sh
../kravn-extension/scripts/build.sh
scripts/build.sh   # leaves target/release/bundle/dmg/
```

The build signs with your Developer ID certificate if the Mac has one. Without it everything
works except using the computer. It is not notarized: on another Mac the system will block it.

How it is built: [`docs/design.md`](docs/design.md). Rules: [`AGENTS.md`](AGENTS.md).

## License

Apache 2.0: [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

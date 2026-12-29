# Design

```
Kravn.app
 ├ ui/            the window: list, search, projects, changes, settings (Leptos, WebAssembly)
 │   └ iframe     the shared panel, one for each open conversation
 ├ src-tauri/     menu bar, notifications, startup, and one relay per conversation
 └ Resources/bin  kravn-core, the Codex engine and kravn-browser
```

## Why

- **An iframe for each chat.** The panel is the same file the editor loads, untouched.
  `web/host.js` gives it what the editor would. The app keeps up to 8; the rest load again
  when chosen, and their work goes on in the agent.
- **The agent is a separate program,** not part of the app. If the app fails, the work goes
  on, and the editor and the browser don't depend on it: [`agent.md`](https://github.com/kravn-ai/kravn-core/blob/main/docs/agent.md).
- **The terminal's environment.** An app opened from the Dock doesn't get the user's `PATH`.
  It is read once from the shell, with an 8 second limit.
- **Chats without a project.** The core always works in a folder, so they get their own,
  `general/`, next to the conversations. At startup the app writes its rules there, and
  permissions that forbid the terminal and editing, for every model. The panel receives
  `folderless` and hides what only makes sense with files. The browser does the same.
- **Projects in Chat** are the same kind of folder, `topics/<id>/`, with one more rule: the
  name, the instructions and the list of files. The files are copies in `.kravn/files/`, and
  any model reads them with the `ReadProjectFile` tool, because the terminal is forbidden.
  The names and instructions are in `app.json`; the rule is written again at every change.
- **Moving or deleting a conversation** first asks the agent to let go of it. A closed one
  stays loaded for a minute with its old folder, and would go on saving there.
- **Startup.** `~/Library/LaunchAgents/com.addlayer.kravn.plist` opens it with `--hidden`.
  It is only written when the app is in an Applications folder.
- **The browser.** At startup it updates the installed `kravn-browser`, so the extension
  works without an extra step.

Preferences are in `app.json`, next to the conversations.

## Tests

- `cargo test`: what doesn't need a window.
- `scripts/build.sh test && test/app.py`: opens the development app with an empty home folder
  and a simulated Claude, and uses it: chat, two at once, permissions, closing, an agent
  failure, settings, turning off.
- `test/side.py`: the list, search and the projects in Chat. It can run at the same time.
- `test/update.py`: goes from one version to the next: [`updates.md`](updates.md).
- `test/editor.py`: Visual Studio Code and the app with the same conversation. It needs
  `../kravn-code/scripts/build.sh` first.

`src-tauri/src/probe.rs` lets those tests drive the window. It is only compiled in the
development build.

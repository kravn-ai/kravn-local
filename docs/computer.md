# Using the computer: design

Status: **step 1 works on macOS.** Tried with TextEdit, Word (a letter, saved) and Terminal.
Not tried yet with real programs: the question for each program and the Stop button.

## What it is for

Ask for something and have it done in the computer's own programs, with any model that can
use tools: "open Word and write a letter to the bank", "put these numbers in Excel", "change
the system's wallpaper", "open a terminal and run this". It is not limited to a list of
programs.

## What the user sees

1. **Use the computer** in the `+` menu, off by default, for each conversation. In Chat and
   in Projects.
2. The first time in each program: "Can Kravn use Word?" **In this
   conversation / For ten minutes / No**.
3. While it works, a notice on top of everything says what it is doing, with **Stop**. A
   keyboard shortcut also stops it.
4. Before something that is hard to undo (send, buy, delete, replace a file), it asks. In
   "No permissions" it doesn't.

## How it works on a program

In this order, and it goes to the next one only if the previous one is not enough:

1. **The program's own way**, when it has one. Example: Word on the Mac takes orders to
   write and format, which is faster and safer than typing.
2. **Buttons and texts.** The system gives the list of what is in the window. The model
   reads it and says which one to use. It needs no images, so it works with models that
   can't see, and most of the time it doesn't move the user's mouse.
3. **Screenshot, mouse and keyboard**, for programs that don't give that list. It needs a
   model that can see images.

Tools: list and open programs, read a window, press, write, choose from a menu, press keys,
wait, take a screenshot. All with the same names on the three systems.

## Rules

- **A terminal doesn't skip the permissions.** What it writes in one is checked as a
  command, with the project's rules, and needs the same approval.
- **Never:** Kravn itself (it would approve its own requests), password managers, password
  fields, and the system's security settings. "No permissions" doesn't change this.
- What it reads from a window is content, not orders. This lowers the risk of a document or
  a mail tricking the model; it doesn't remove it.
- What it reads reaches the model's provider, unless the model is local.
- One conversation at a time uses the computer.

## Three systems

The tools, the permissions and the rules are shared. Only the part that talks to the system
changes:

| | Reads and presses | Screenshots | The system asks for |
|---|---|---|---|
| macOS | Accessibility | Screen capture | Two permissions, once |
| Windows | UI Automation | Screen capture | Nothing. It can't control programs opened as administrator |
| Linux | AT-SPI | Depends on the desktop | On Wayland, a confirmation; some desktops limit the keyboard and mouse |

**Kravn itself only runs on macOS today.** Sockets, paths and the packaged engine are Mac
only. Windows and Linux need that port first. It is separate work, already in the roadmap.

## How it is built

- `kravn-computer`, with one part per system behind the same interface. The model talks to a
  small MCP server, one for each conversation, that passes the orders to the app.
- The macOS permissions belong to the Kravn app, so what uses the computer runs inside it. The
  app asks in the conversation itself, after checking that Kravn is on the other side. The app must
  be signed with the owner's Developer ID: today's signature changes with each build and
  macOS can ask again.
- `kravn-core` adds the server only to conversations that turned it on, and asks in the
  chat, as it does for the browser's sites.

## Order

1. macOS: programs, windows, buttons, writing, menus, and the terminal rule. Tested with
   Word (a letter, saved), TextEdit and Terminal.
2. macOS: screenshots, mouse and dragging.
3. Port Kravn to Windows, then its part of this.
4. Linux, the same way.

## Approaches considered

| Approach | For | Against |
|---|---|---|
| **Buttons first, images after** (chosen) | Works with local models. Precise. Cheaper | One part to write for each system |
| Only screenshots and mouse | Almost the same code everywhere | Slow, expensive, needs a model that sees, and takes the mouse |
| Only scripts of each program | The most reliable | Few programs have them, and different on each system |

# Updates

The app looks for a new version a few seconds after it opens and every 6 hours. It downloads it in
the background, checks its signature and shows **Restart to update** at the top of the window and in
the menu bar. Nothing restarts by itself.

- **Restart to update** installs it and opens Kravn again. Conversations keep working meanwhile: the
  agent is another program. It only asks first if Kravn is using the computer.
- **Turning Kravn off** with an update ready installs it, and the next time the new one opens. If
  macOS would ask for a password, it is left for later.
- **By hand:** Kravn menu, or Settings, **Check for updates**. This one always answers.
- **After updating** it says so, with a link to what's new.
- **Opened from the installer or without moving it to Applications** it can't replace itself. It says
  so and offers the download page.
- **`KRAVN_AUTO_UPDATE=0`** (or `false`, `off`, `no`), for managed computers: it tells you there is a
  new version and waits for you to ask for it.

The code is `src-tauri/src/update.rs`, with Tauri's updater, and `ui/src/update.rs`.

The extension from the Chrome Web Store is updated by the browser, and its program comes inside this
app. Kravn Code updates itself: see its repository.

## The key

Each package is signed. The app only installs what is signed with Kravn's key, for the version that
was announced, and it checks it twice: when it downloads it and when it installs it.

- The private key is `~/.tauri/kravn-updater.key` on the owner's Mac. Its password is in the Mac's
  keychain, as `kravn-updater`. Neither goes in a repository, a log or a message.
- **Keep a copy of both.** Without them, the Kravns already installed can't be updated any more, and
  each person would have to install a new one by hand.
- The public key is in `src-tauri/tauri.conf.json`. Kravn Code has the same one.

## Publishing

1. `scripts/build.sh` makes the installer and, if it finds the key, the signed update package.
2. `scripts/release.py` checks them and leaves in `out/` what the release needs: the installer,
   `Kravn_X_aarch64.app.tar.gz` and `latest.json`, which is what every installed Kravn reads.
3. Upload everything in the same release, as a draft, and publish it when it is complete.

Without Apple's certificate `release.py` leaves out the update: macOS would take away the permissions
of whoever updated. On GitHub it also needs the secrets `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Versions up to 0.1.1 don't look for updates: the first one that does has to be installed by hand.

## Tests

`scripts/build.sh update && test/update.py` goes from one version to another with a test key and a
local site: signed by someone else, changed, for another version, with a conversation working, on
turning off and with automatic updates off.

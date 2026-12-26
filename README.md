# Rydd

A to-do app for the desktop, heavily inspired by Things 3.

<p align="center">
  <img src="docs/screenshot-light.jpg" alt="The Today list in light mode" width="49%">
  <img src="docs/screenshot-dark.jpg" alt="The Today list in dark mode" width="49%">
</p>

Things 3 is my favourite to-do app, but it only runs on Apple's devices. I want something like it that isn't tied to one platform, so I'm building my own. The sidebar, the lists, the way a to-do opens in place and most of the look are copied from Things as closely as I could manage. Rydd isn't affiliated with Cultured Code, who make Things.

Rydd means "tidy up" in Norwegian.

It's made with Tauri. The data and the logic live in Rust and the window is a web view with Solid on top. I use a Mac, so that's where it gets the most care. There are Windows and Linux builds too, but I don't use those myself.

## What it does

- Inbox, Today with This Evening, Upcoming, Anytime, Someday and the Logbook
- Projects with headings, and areas
- To-dos that open in place, with notes, checklists and tags
- Dates, deadlines and reminders, and typing dates like `fri 8pm` or `in 3 days`
- Repeating to-dos
- Events from your calendar in Today and Upcoming, on a Mac
- Quick Entry from anywhere with Ctrl+Space
- Keyboard shortcuts close to the ones in Things, and drag to reorder
- Encrypted sync between your computers through a shared folder, if you want it
- Areas and projects you can keep on one computer, out of the sync
- Issues and pull requests from GitHub and GitLab as to-dos, showing whether they're open, closed or merged
- A `rydd` command for the terminal
- English and Norwegian, light and dark mode

## Download

The builds for macOS, Windows and Linux are on the [releases page](../../releases). They aren't signed, so the first time you open Rydd:

- On a Mac, macOS says it can't check the app. Open System Settings, go to Privacy & Security and click Open Anyway.
- On Windows, SmartScreen warns you about it. Click More info, then Run anyway.

## Syncing

Sync is off until you turn it on in Settings. Pick a folder that something like Syncthing or the Nextcloud client keeps the same on your devices. Each computer writes its own file there and reads the others'. The files are encrypted, so whoever runs the server or the folder can't read your to-dos. The first computer makes a code, and the others ask for it once. You can see it again in Settings.

## In the terminal

`rydd` can add to-dos, show the lists and tick things off, also while the app is open.

```
rydd add Call the dentist --when "fri 10am"
rydd today
rydd search dentist
rydd done 8f7e
```

The short code is the start of the to-do's id, and the lists show it. `rydd --help` has the rest. Add `--json` if you want to use the to-dos in a script.

- On a Mac, choose Install Command Line Tool… from the Rydd menu first.
- On Linux, the .deb and .rpm packages put it in place.
- On Windows, it's `rydd-cli.exe` in the folder Rydd is installed in.

## Your data

Everything is in an SQLite database called `rydd.db`, in this folder:

- macOS: `~/Library/Application Support/app.rydd`
- Windows: `%APPDATA%\app.rydd`
- Linux: `~/.local/share/app.rydd`

You can read it with any SQLite tool. This counts what you finished each month:

```sql
SELECT strftime('%Y-%m', completed_at / 1000, 'unixepoch', 'localtime') AS month, count(*)
FROM tasks WHERE status = 'COMPLETED' AND trashed_at IS NULL
GROUP BY month;
```

Use Rydd or `rydd` to change things. Edits made straight in the database can go wrong when you sync, and the tables may change in a later version.

For a backup, run `sqlite3 rydd.db "VACUUM INTO 'backup.db'"`. Copying the file while Rydd is open can miss the latest changes.

## Building

```
pnpm install
pnpm start
```

You need Rust, Node and pnpm.

## License

GPL-3.0. See [LICENSE](LICENSE).

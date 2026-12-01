# Configuration

Maestro keeps one file, `maestro.config.json`. The app writes it; you rarely edit it by hand.
[`maestro.config.example.json`](../maestro.config.example.json) shows the shape.

| System | Where |
| --- | --- |
| Windows | beside the program, or `%APPDATA%\Maestro` when that folder cannot be written |
| macOS | `~/Library/Application Support/Maestro` |
| Linux | `~/.config/maestro` |

| Field | Meaning |
| --- | --- |
| `hotkey` | The key that shows and hides the window, for example `Ctrl+Shift+Space` or `Alt+Space`. Read at start. |
| `darkHotkey` | The key that makes the screens dark and brings them back. `Ctrl+Alt+D` when absent; `""` for none. Read at start. |
| `checkUpdates` | `true` to ask GitHub for the latest release at each start. Off unless you turn it on. |
| `remote.on`, `port` | [Remote access](remote.md): whether it is on, and the port it listens on (4747). |
| `remote.page` | For work on the remote page only: a file to serve in place of the built-in page. Leave it out otherwise. |
| `remote.devices[]` | The paired devices: a name, when each was paired and last seen, the SHA-256 of its token (never the token), and what it may do (`type`, `screens`, `control`, with `screensUntil` and `controlUntil` as times, 0 for no end). Written by the app. |
| `remote.secureOnly` | Other devices are answered at the secure address only; the plain one sends them on. Set on the Remote access screen. |
| `board.on`, `paused`, `port` | [The board](board.md): whether sessions you start are given it, whether it is paused, and the port it answers this computer on (4749). |
| `projects[].name`, `root` | The name shown and the folder, as Windows opens it |
| `projects[].runs` | Where this project's agent runs: `wsl` or `windows` on Windows, `native` on macOS and Linux |
| `projects[].wslRoot`, `distro` | The folder as WSL sees it, and the distro (WSL projects) |
| `projects[].claudeHome`, `memoryDir` | Claude's own folder and the project's memory folder |
| `projects[].favorite` | Listed first, with one-click start buttons |
| `projects[].dev` | The command that starts the project's dev server, when it is not the `dev` (or `start`, or `serve`) script of its `package.json`: for example `cd web && npm run dev`. Set by clicking the command under Dev servers on the home screen. |
| `projects[].audits` | Extra folders whose `.md` and `.txt` files appear under Audits |
| `projects[].kit` | Optional: a script that answers the Ship and Checks screens ([kit.md](kit.md)) |

Per project, `<harness>/maestro.json` may hold `{ "hot": ["src/a.ts", …], "limit": 120000 }`: the files whose rule load the
home screen measures, and the number of characters it is held against.

## What Maestro writes

On disk, only this:

- `maestro.config.json` and `maestro.log` (interface errors), in the folder above.
- `artifacts.json`, in the app's own data folder: which artifacts each session record was found to hold, so the records are
  not read again. It can be deleted.
- A memory, skill or rule when you save an edit. The first copy of a changed file each day is kept in `<harness>/archive/`
  (skills: `~/.claude/backups/`). A retired rule is kept in `<harness>/archive/retired-laws.md`.
- The starter harness, when you ask for it: missing files only, nothing is replaced.
- `term.sh`, `tmux.conf`, `playwright.json` and `board-hook.sh` in `~/.local/share/maestro/` (on Windows inside the WSL distro), the first time a session is
  opened. See [wsl/README.md](../wsl/README.md).
- With [the board](board.md) on: `board.jsonl` (the messages) and `board.keys.json` (the sessions that have the board, with
  the hash of each one's key) in the folder above, and a few small files per session in `~/.local/share/maestro/board/`
  (what the session is started with, and what its hooks read). A session's files go when it is ended in Maestro.
- A new copy of the program, when you install an update. The one it replaces is kept beside it with `.old` added until the
  next start.
- Start at sign-in, when you tick it: one value under the current user's `Run` registry key on Windows, a launch agent in
  `~/Library/LaunchAgents` on macOS, an entry in `~/.config/autostart` on Linux.

The first thing asked in a session is shown in lists. Anything that looks like a pasted login is cut from that line before it
is displayed.

## Network

There is no telemetry. The interface talks to the Rust side over the window's own IPC.

Nothing listens on the network unless you turn [remote access](remote.md) on. It then answers only what arrives over your
Tailscale network, and only devices you have paired.

With [the board](board.md) on, Maestro also listens on port 4749 for its own sessions. That port answers this computer only
(127.0.0.1), and only a session Maestro gave a key to.

The only request Maestro makes on its own is the update check: one question to GitHub's public API, made when you open the Updates screen,
or at start if you turned `checkUpdates` on. An update is downloaded over HTTPS from this repository's releases and is not
signed.

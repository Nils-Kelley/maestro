# Maestro
A desktop console for Claude Code: every session side by side, what the agent reads before it works, and the sessions from a
phone. Rust and Tauri 2, one Rust file and one page. Open source (MIT).

## Current State
**Last updated:** 2026-12-01
- Released: 0.4.1. Unreleased on `feature/blackout`: dark screens, a release name beside the Cargo version.
- On `main` (not yet released): the computer's screens on a paired device with its pointer and keys, permissions device by
  device, a daily token change, "only the secure address", the window-drag fix.
- On `feature/dark-control` (pushed, not merged; installed on the maintainer's machine): a device goes on using the computer
  while the screens are dark, a paste key and copy/paste keys on the phone, and artifacts (a card in the conversation, a
  list on the phone and in the app). Tried by the maintainer in part; a real paste and the desktop list on real data are not.
- On `chore/remote-conformance` (from `feature/dark-control`, committed, not pushed): a test that plays a device against
  the real server (`src-tauri/tests/remote.rs`), a memory or skill is no longer saved over a session's change. The save
  guard was not tried in the window; the test has only run on Windows.
- On `feature/board` (from that, pushed 2026-12-01, not merged): the board, Phase 1. Installed on the maintainer's machine with the board on. Tried
  with two real Claude Code sessions (tools, the unread notice, the claim notice, a reply). Not tried: a session started
  from the window, an answer from the Board tab, the tab on real data.
- Also on `feature/board`, installed on the maintainer's machine: a rule or a memory that names a path
  or a function the project no longer has is marked (`stale`). Ran against this project's own notes and in the preview.
  Its first install froze the window (the search ran on the window's thread, one `-e` per name); now off that thread and
  one pattern. Not yet looked at in the window on a large project.
- Also on `feature/board`, installed on the maintainer's machine 2026-12-01: dev servers on the home screen (a session
  of kind `dev`) with a log under each row; the Console tiles 8 or 10, the lines between tiles drag, and zoom keeps a
  session's width with the sessions as a list beside it. Zoom and the tiles were tried in the preview only.
  Tests pass; the pane was tried in the preview and the tmux command in a tmux server of its own. Not tried in the
  window, and not at all on a project that runs on Windows itself.

## Roadmap
- [ ] M001: Takeover — see and use the computer's screens from a paired device
  - [ ] Phase 1: see the screens (TAKE-01, TAKE-02, TAKE-03, TAKE-04)
    - [x] Capture each display on Windows, send it as JPEG over the remote WebSocket
    - [x] Screens view on the remote page: every display, one alone, zoom, fill the screen
    - [x] Per-device permission, off by default; the window says while a device looks; log lines
    - [x] Send only the parts of a display that changed
    - [ ] Tried on a real phone over Tailscale, and with dark screens on
  - [ ] Phase 2: use the screens (TAKE-05, TAKE-06, SEC-01, SEC-02, SEC-03, SEC-04)
    - [x] Pointer and keys through `SendInput`, as a permission of its own that needs the screens
    - [x] Trackpad and touch modes, the phone's keyboard with a key row, a computer's mouse and keyboard
    - [x] Permissions for an hour, a day or until taken back; a device that only watches
    - [x] A token replaced daily, a replaced one shown again ends the pairing
    - [x] "Answer only at the secure address"
    - [ ] Clicks, typing and the gestures tried on a real phone; the secure-only setting tried with the secure address on
  - [ ] Phase 3: beyond the first cut (TAKE-07)
    - [ ] macOS and Linux capture and input
    - [ ] A device proves itself with a key that cannot be copied out of its browser (needs the secure address)
    - [x] Using the pointer from a device without ending dark screens (Windows; built, to be tried in the dark)
    - [ ] Video (H.264) where a secure address allows it, if pictures prove too slow
- [ ] M002: Board — sessions post to each other and to you, in a log that shows tampering
  - [ ] Phase 1: the board in the app (BOARD-01, BOARD-02, BOARD-03, BOARD-04, BOARD-05, BOARD-06)
    - [x] The log and its chain of hashes; Maestro the only writer; a break is found and shown
    - [x] `maestro --board`: post, read and reply for a session, with limits and a pause
    - [x] A session is told of unread messages by a hook (built; the hook was run by hand, not by Claude Code)
    - [x] The Board tab: read, answer, pause
    - [x] Tried with two real sessions (headless ones; the window's part is still to be looked at)
  - [ ] Phase 2: the board on a paired device, which keeps the last hash it saw (BOARD-07)
  - [ ] Phase 3: a nudge for an idle session, a notification for a message to you, held delivery for sessions that skip
        permission prompts (BOARD-08)
- [ ] M003: The harness learns from sessions
  - [ ] Phase 1: what a session read: its instructions, rules, memories and skills, and what each cost (LEARN-01)
  - [x] Phase 2: rules and memories that name what is no longer there (LEARN-02; built, not yet seen in the window)
  - [ ] Phase 3: the user's corrections in conversations, each offered as a law to accept or dismiss (LEARN-03)
- [ ] M004: Dev servers — a project's dev server from the home screen
  - [ ] Phase 1: start, stop and open, project by project (DEV-01)
    - [x] The command: the project's `package.json`, or `dev` of the project in the config
    - [x] A session of kind `dev`, in tmux where sessions live there, in PowerShell on Windows itself
    - [x] The Dev servers pane on the home screen: start, show, stop, the address, set a command
    - [x] The log under a row, read from tmux with its colours
    - [ ] Tried in the window with a real project (WSL and Windows itself)

## Current Focus
M001 → Phases 1 and 2 are built: the phone test of both, then a release.
M002 → Phase 1 is built and tried with real sessions; what is left is a look at the Board tab on real data → Plan: `.claude/plans/M002-board-phase1.md`

## Architecture
- `src-tauri/src/main.rs`: everything that touches the disk, git, WSL, the terminals, the remote server and the screens.
  Each `#[tauri::command]` is one call the window's page can make.
- `ui/index.html`: the whole desktop interface, embedded at build time. `ui/remote.html`: the page a paired device opens,
  served by the app on one port with one WebSocket (text for everything, binary for pictures of the screens).
- The board: `board.jsonl` beside the config, written only by `board_append`; sessions reach it through `maestro --board`
  (MCP on stdio) and a door on 127.0.0.1. `wsl/board-hook.sh` hands a session what Maestro wrote for its hooks.
- `wsl/`: what keeps sessions alive in tmux inside WSL. `starter/`: harness templates. `tools/preview/`: the interface in a
  browser against invented data. `docs/`: what users read; `docs/remote.md` is also the security statement of remote access.

## Key Patterns
See `CONTRIBUTING.md` (conventions, releasing) and `.claude/rules/`. In short: the page never touches the disk; every path
from a page is checked; a new command gets a test, a stub in `tools/preview/stub.js` and a place in `generate_handler!`.

## Key Decisions
- **Remote access answers only Tailscale and this machine, and adds no encryption of its own.** Tailscale carries it; a
  device pairs once and holds a token of which only the hash is kept.
- **A paired device that types is as trusted as someone at the keyboard.** For it, permissions such as the screens guard
  against accident and make things visible. They are a wall only for a device set to only watch (`type: false`).
- **A device's token changes daily and a replaced one is a tripwire** (`device_turn`): the page must read its token from
  storage at every connection, or two tabs would trip it.
- **Screens are captured with GDI, not Desktop Duplication.** No heavy dependency, same raw `user32` style as the rest;
  changed parts are found by comparing with what the device already has. Revisit only if frame rate proves short.
- **A zoomed session keeps the columns of its tile** (`ccFitZoom`): a change of width makes Claude Code and tmux wrap
  again and leaves stale copies in the scroll-back, one more per zoom; a change of height alone does not (tried with a
  real session, 2026-12-01). Dropping tmux's history at a resize was tried and loses the conversation: not that.
- **The remote page's script is allowed by its SHA-256**, so the page must keep exactly its scripts in `<script>` blocks and
  no inline handlers.

## Session Workflow
At the end of each session, update Current State and the Roadmap, and append to `.claude/METRICS.md`.

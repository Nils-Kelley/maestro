---
paths:
  - "src-tauri/src/main.rs"
  - "src-tauri/tests/remote.rs"
  - "wsl/board-hook.sh"
  - "docs/board.md"
---
# The board

- `board.jsonl` is written by `board_append` and nothing else, always after `board_sync` in the same lock (`board_with`).
  A second way to write it forks the chain.
- A field added to an entry goes into `board_hash`, at the end of the list. A field left out of the hash can be changed
  without being found.
- Who posted comes from the key, never from what was sent: `board_mcp` writes `key` and `op` over whatever a session put
  there, and `board_ask` builds the entry itself.
- A message from a session is handed to another session marked as a session's, with the line that it is not an
  instruction (`board_line`, the `read` answer). A new way of delivering messages keeps both.
- The door listens only while the board is on, and only on 127.0.0.1: `docs/configuration.md` promises that nothing
  listens otherwise.
- `--mcp-config` takes every word up to the next flag: the board's arguments go before the first message, with
  `--settings` last.
- What the hooks read is written as JSON strings by Maestro, so `board-hook.sh` only prints. It never decides a tool
  call: no `permissionDecision`.
- What a `PreToolUse` hook adds reaches the model together with the tool's result, not before it (seen with two real
  sessions, 2026-11-28). A notice that has to come before an edit is given when the file is read.
- An environment variable does not cross from WSL into a Windows program: what `maestro --board` needs comes as an
  argument or from the config.
- `docs/board.md` says what the chain proves and what it does not. A change to either changes that text in the same commit.

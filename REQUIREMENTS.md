# Requirements

| ID | Requirement | Milestone | Status |
|----|-------------|-----------|--------|
| TAKE-01 | A paired device shows every display of the computer, and one of them alone, enlarged and filling its screen | M001 | built, not yet tried on a phone |
| TAKE-02 | A device sees the screens only after it was allowed to at the computer; off for a new device; taken back within seconds | M001 | built |
| TAKE-03 | The computer shows while a device is looking, and writes each start and end to its log | M001 | built |
| TAKE-04 | Usable on mobile data: a still display costs nothing, a small change costs a few kilobytes | M001 | built, measured on one machine |
| TAKE-05 | A paired device moves the pointer, clicks, scrolls and types on the computer, under a permission of its own | M001 | built; pointer and one key checked on one machine, clicks and typing not yet |
| TAKE-06 | Touch input that suits a phone: trackpad mode, direct touch when enlarged, the phone's keyboard and dictation | M001 | built, not yet tried on a phone |
| TAKE-07 | The screens on macOS and Linux | M001 | pending |
| SEC-01 | What a device may do is given device by device, for a time or until taken back; a device can be set to only watch | M001 | built |
| SEC-02 | A device's token is replaced daily; a replaced token shown again ends the pairing | M001 | built |
| SEC-03 | Other devices can be answered at the secure (TLS) address only | M001 | built, not yet tried with the secure address on |
| SEC-04 | The remote page runs only its own script, named by its SHA-256 | M001 | built |
| BOARD-01 | A session posts a message to another session, a project, everyone or the user, and reads what is addressed to it | M002 | built; tests pass; tried with two real sessions on 2026-11-28, the Board tab not yet seen on real data |
| BOARD-02 | The user reads every message in the app and answers; only the user's own posts carry the user's name | M002 | built; tests pass; tried with two real sessions on 2026-11-28, the Board tab not yet seen on real data |
| BOARD-03 | Every message is in a log only Maestro writes, each entry carrying the hash of the one before; a change behind the app's back is found and shown | M002 | built; tests pass; tried with two real sessions on 2026-11-28, the Board tab not yet seen on real data |
| BOARD-04 | A message from a session reaches another as information marked with its sender, never as the user's instruction; the board approves nothing | M002 | built; tests pass; tried with two real sessions on 2026-11-28, the Board tab not yet seen on real data |
| BOARD-05 | Limits on length, posts an hour and replies in a thread, and a pause for everything | M002 | built; tests pass; tried with two real sessions on 2026-11-28, the Board tab not yet seen on real data |
| BOARD-06 | A working session is told of unread messages without being asked; the board is off until turned on | M002 | built; tests pass; tried with two real sessions on 2026-11-28, the Board tab not yet seen on real data |
| BOARD-07 | The board on a paired device; the device keeps the last hash it saw and says when the computer's log no longer holds it; a watch-only device cannot post | M002 | pending |
| BOARD-08 | An idle session is nudged; a message to the user notifies the phone; sessions that skip permission prompts get messages only after the user lets them through | M002 | pending |
| LEARN-01 | For each session: which instructions, rules, memories and skills it was given, and roughly what each cost in tokens | M003 | pending |
| LEARN-02 | A rule or a memory that names a file, a function or a command that no longer exists is marked, with what is missing | M003 | built; ran on this project and in the preview, not yet seen in the window |
| DEV-01 | A project's dev server is started and stopped from the home screen, project by project, with the project's own command or one the user set; the row shows that it runs, opens its address and shows its log | M004 | built; tests pass; tried in the preview and the command in tmux, not yet in the window |
| LEARN-03 | Corrections the user made in conversations are found and each offered as a law for a rules file, to accept, change or dismiss; nothing is written without the user | M003 | pending |

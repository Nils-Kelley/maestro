#!/bin/bash
# board-hook.sh <event> <session> — what Claude Code's hooks run in a session that was started with Maestro's board.
# Maestro keeps two small files per session in board/ beside this script and this only hands them on:
#   <session>.unread   one line, there while messages wait for the session: said after a tool call and with each prompt
#   <session>.claims   path<TAB>what to say, one line per file another session of the project holds: said when the session
#                      reads that file, and again with an edit of it. (Claude Code hands on what is said before an edit
#                      together with the edit's result, so the reading is the moment that comes in time.)
# Each text is already a JSON string. Nothing is decided here: a tool call goes on as it would have.
d="$(cd "$(dirname "$0")" && pwd)/board"
say() { printf '{"hookSpecificOutput":{"hookEventName":"%s","additionalContext":%s}}\n' "$1" "$2"; }
# what Maestro wrote about the file this tool call names, if another session holds it
held() {
  [ -s "$d/$1.claims" ] || return 1
  while IFS=$'\t' read -r path text; do
    [ -n "$path" ] || continue
    case "$2" in *"$path"*) printf '%s' "$text"; return 0 ;; esac
  done < "$d/$1.claims"
  return 1
}
case "$1" in
  UserPromptSubmit) f="$d/$2.unread"; [ -s "$f" ] && say "$1" "$(head -n 1 "$f")" ;;
  PostToolUse) in=$(cat); f="$d/$2.unread"; note=""
    case "$in" in *'"tool_name":"Read"'*|*'"tool_name": "Read"'*) note=$(held "$2" "$in") ;; esac
    # both at once are two strings: said as one, the end of the first joined to the start of the second
    if [ -s "$f" ] && [ -n "$note" ]; then u=$(head -n 1 "$f"); say "$1" "${u%\"} ${note#\"}"
    elif [ -s "$f" ]; then say "$1" "$(head -n 1 "$f")"
    elif [ -n "$note" ]; then say "$1" "$note"; fi ;;
  PreToolUse) in=$(cat); note=$(held "$2" "$in") && say "$1" "$note" ;;
esac
exit 0

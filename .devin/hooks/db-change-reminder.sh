#!/usr/bin/env bash
# PostToolUse hook for file writes/edits: inject verification context when db code changes.
# stdin: hook event JSON with tool_input.file_path

input=$(cat)
path=$(printf '%s' "$input" | python3 -c 'import sys,json; ti=json.load(sys.stdin).get("tool_input",{}); print(ti.get("file_path") or "")' 2>/dev/null)

case "$path" in
  *src/db/*)
    cat <<'JSON'
{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"You edited src/db/. Before finishing this task you MUST run `cargo test --test migrations` and confirm it passes. Remember: CREATE TABLE changes alone never migrate existing databases — both paths need verification."}}
JSON
    ;;
esac

exit 0

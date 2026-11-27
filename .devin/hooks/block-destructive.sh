#!/usr/bin/env bash
# PreToolUse hook for exec: block destructive commands. Exit 2 = block.
# stdin: hook event JSON with tool_input.command

input=$(cat)
cmd=$(printf '%s' "$input" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("tool_input",{}).get("command",""))' 2>/dev/null)

case "$cmd" in
  *"rm -rf"*|*"rm -fr"*|*"git reset --hard"*|*"git push --force"*|*"git push -f"*|*"git clean -f"*|*"git checkout --"*|*"git restore "*)
    cat <<'JSON'
{"decision":"block","reason":"Destructive command blocked by project hook. Use targeted removal of files you created, or ask the user to run this themselves."}
JSON
    exit 2
    ;;
esac

exit 0

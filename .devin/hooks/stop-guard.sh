#!/usr/bin/env bash
# Stop hook: don't let the agent finish while the build is broken.
cd "$DEVIN_PROJECT_DIR" 2>/dev/null || exit 0

if ! cargo check --quiet >/dev/null 2>&1; then
  cat <<'JSON'
{"decision":"block","reason":"cargo check fails — fix the build before stopping."}
JSON
  exit 2
fi

exit 0

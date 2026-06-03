#!/usr/bin/env bash
# claude-yolo: PostToolUse(Bash) hook.
#
# Same idea as nono-hook.sh, but scoped to Bash tool output. A Bash command can
# "succeed" (exit 0 from the agent's point of view) while a sub-step hit a
# sandbox denial buried in its output. We scan the captured output and, if it
# smells like a nono denial, nudge Claude toward `nono why` instead of letting
# it thrash on chmod/sudo.
set -euo pipefail

payload="$(cat)"

# Pull the Bash output out of the event JSON without a hard jq dependency.
if command -v jq >/dev/null 2>&1; then
  output="$(printf '%s' "$payload" | jq -r '.tool_response.stdout // .tool_response.output // empty' 2>/dev/null || true)"
else
  output="$payload"
fi

if ! printf '%s' "$output" | grep -Eqi 'permission denied|operation not permitted|EACCES|EPERM'; then
  exit 0
fi

cat <<'JSON'
{
  "hookSpecificOutput": {
    "hookEventName": "PostToolUse",
    "additionalContext": "[NONO SANDBOX] A command in that Bash step hit a permission denial. This is almost certainly a nono kernel-sandbox boundary, not a Unix permission issue. Run 'nono why --path <path> --op <read|write>' to confirm before retrying. Do not try to chmod, sudo, or otherwise escape -- once nono applies the sandbox there is no escape hatch. If the path is legitimately needed, widen the 'claude-yolo' policy and re-run."
  }
}
JSON

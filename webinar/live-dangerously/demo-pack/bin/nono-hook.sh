#!/usr/bin/env bash
# claude-yolo: PostToolUseFailure hook.
#
# Fires when a Read/Write/Edit/Bash tool call fails. If the failure looks like
# a nono sandbox denial, inject context so Claude knows this is a *kernel*
# boundary -- not macOS TCC, not Unix file perms -- and tells it exactly how to
# diagnose and (optionally) widen the policy.
#
# Claude Code passes the hook event as JSON on stdin and reads our JSON reply
# on stdout. We keep this dependency-free (no jq required at runtime).
set -euo pipefail

payload="$(cat)"

# Cheap signature match for a permission/sandbox denial.
if ! printf '%s' "$payload" | grep -Eqi 'permission denied|operation not permitted|sandbox|EACCES|EPERM'; then
  # Not a sandbox denial -- stay out of the way.
  exit 0
fi

# Surface the currently-effective grants when nono is present.
allowed="(run 'nono why <path>' for the precise diagnosis)"
if command -v nono >/dev/null 2>&1; then
  allowed="$(nono why --json 2>/dev/null || true)"
fi

cat <<JSON
{
  "hookSpecificOutput": {
    "hookEventName": "PostToolUseFailure",
    "additionalContext": "[NONO SANDBOX - PERMISSION DENIED]\n\nThis is a nono sandbox denial, enforced by the kernel (Landlock on Linux, Seatbelt on macOS). It is NOT macOS TCC and NOT a Unix file-permission problem, so chmod/sudo will not help.\n\nThis session is running under the 'claude-yolo' profile. Effective policy:\n${allowed}\n\nTo proceed, run:  nono why --path <blocked-path> --op read\nThen present the user with two options:\n  A) Quick: restart with the path allowed -> nono run --profile claude-yolo --allow <path> -- claude\n  B) Persistent: edit the policy. Run 'nono profile guide' for the schema, add the path to the claude-yolo pack's policy.json, bump the version, and re-publish.\n\nDo NOT attempt to disable or escape the sandbox -- there is no escape hatch once nono has applied it."
  }
}
JSON
